//! The heart of ScreenVeil: owns settings, scenes and activity, and coordinates the veil, global
//! shortcuts, the tray icon and automatic triggers.
//!
//! Window messages (shortcuts, tray clicks, timers) become `Command`s. They run immediately when
//! the controller is free, or a moment later if the dashboard is using it right then.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use screenveil_core::i18n::{self, scene_name, tr, Key};
use screenveil_core::scenes;
use screenveil_core::storage::{AppDataStore, MAX_ACTIVITY_ENTRIES};
use screenveil_core::*;
use uuid::Uuid;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::covers::{self, Choice, WM_APP_COVERED_WINDOW_CLOSED, WM_APP_COVER_SELECTED};
use crate::overlay::{self, OverlayOptions};
use crate::win::hotkeys::{HotkeyService, HotkeyStatus};
use crate::win::monitors::{self, MonitorInfo};
use crate::win::tray::{self, MenuItem, Tray, WM_TRAY};
use crate::win::{self as w, auth, capture, keyhook, system, Hwnd};

pub const CLASS_NAME: &str = "ScreenVeil.Controller.5B8E2C1A";
pub const WM_APP_SHOW: u32 = WM_APP + 10;
pub const WM_APP_TOGGLE: u32 = WM_APP + 11;
pub const WM_APP_UNVEIL_REQUEST: u32 = WM_APP + 12;
pub const WM_APP_STOP_RECORDING: u32 = WM_APP + 13;
/// Same as pressing the cover shortcut (sent by `ScreenVeil.exe --cover`).
pub const WM_APP_COVER: u32 = WM_APP + 14;
/// Same as "Exit" in the tray menu, including the identity check (sent by `ScreenVeil.exe --exit`).
pub const WM_APP_EXIT: u32 = WM_APP + 15;

/// Why the owner's identity is being confirmed.
const AUTH_EXIT: isize = 1;
const AUTH_TURN_OFF_PROTECTION: isize = 2;

const TIMER_IDLE: usize = 1;
const TIMER_SAVE: usize = 2;
const TIMER_RETRY: usize = 3;

const MENU_TOGGLE: u32 = 1;
const MENU_PANIC: u32 = 2;
const MENU_OPEN: u32 = 3;
const MENU_EXIT: u32 = 4;
const MENU_COVER_ADD: u32 = 5;
const MENU_SCENE_BASE: u32 = 100;

#[derive(Debug, Clone)]
enum Command {
    Hotkey(HotkeyAction),
    Toggle(VeilTrigger),
    Panic,
    Unveil,
    ShowDashboard,
    SetActiveScene(Uuid),
    /// Choose a part of the screen to cover (only when nothing is covered).
    AddCover,
    /// The cover shortcut: cover a fresh area, or remove the cover.
    CoverShortcut,
    CoverSelected,
    CoveredWindowClosed,
    /// Exit, after confirming it's the owner if that protection is on.
    Exit,
    AuthResult { verified: bool, purpose: isize },
    IdleTick,
    SessionLocked,
    DisplaysChanged,
    TaskbarCreated,
    TrayMenu,
}

/// What the dashboard window should show when it opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardMode {
    Dashboard,
    Onboarding,
}

pub struct Controller {
    pub store: AppDataStore,
    pub settings: AppSettings,
    /// The settings as last applied (side effects run when `settings` differs from this).
    applied: AppSettings,
    pub scenes: Vec<PrivacyScene>,
    pub activity: Vec<ActivityEntry>,
    current_entry: Option<Uuid>,
    hotkeys: HotkeyService,
    statuses: BTreeMap<HotkeyAction, HotkeyStatus>,
    window: Hwnd,
    idle_fired: bool,
    /// When a video (or a full-screen app) last kept the screen on, for Auto-Veil.
    screen_kept_on_at: Option<Instant>,
    /// Whether the last Auto-Veil check saw the screen kept on (to log only the changes).
    screen_was_kept_on: bool,
    lock_registered: bool,
    /// True while the veil shows a preview (it isn't recorded as a session).
    pub previewing: bool,
    pub exiting: bool,
    dashboard_request: Option<DashboardMode>,
    pub dashboard_open: bool,
    pub dashboard_window: Hwnd,
    /// Bumped whenever scenes change, so the dashboard can refresh previews and lists.
    pub revision: u64,
    /// The parts of the screen that are covered right now. Never saved: each cover is chosen fresh.
    pub covers: Vec<CoverArea>,
    /// The displays as they were when the last cover was placed, to notice when it no longer fits them.
    cover_displays: Vec<MonitorInfo>,
    /// Veil every display until the next unveil, even if only the main one is normally veiled.
    veil_every_display: bool,
}

thread_local! {
    static CONTROLLER: RefCell<Option<Controller>> = const { RefCell::new(None) };
    static PENDING: RefCell<VecDeque<Command>> = const { RefCell::new(VecDeque::new()) };
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
    static WINDOW: Cell<Hwnd> = const { Cell::new(0) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

/// The hidden controller window (hotkeys, tray, timers).
pub fn window() -> Hwnd {
    WINDOW.with(|w| w.get())
}

/// Runs `f` with the controller, or returns `None` if it is busy (re-entrant call) or gone.
pub fn with<R>(f: impl FnOnce(&mut Controller) -> R) -> Option<R> {
    CONTROLLER.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        let controller = guard.as_mut()?;
        Some(f(controller))
    })
}

fn tray_notify(title: &str, message: &str) {
    TRAY.with(|t| {
        if let Ok(t) = t.try_borrow() {
            if let Some(t) = t.as_ref() {
                t.notify(title, message);
            }
        }
    });
}

fn tray_tooltip(text: &str) {
    TRAY.with(|t| {
        if let Ok(t) = t.try_borrow() {
            if let Some(t) = t.as_ref() {
                t.set_tooltip(text);
            }
        }
    });
}

// ------------------------------------------------------------------------------------- startup

/// Creates the controller window, loads everything and starts shortcuts, tray and Auto-Veil.
pub fn init(started_with_windows: bool) -> Result<(), String> {
    let class = w::register_class(CLASS_NAME, wnd_proc, 0);
    let window = unsafe {
        CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), w::wide("ScreenVeil").as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), w::instance(), null())
    } as Hwnd;
    if window == 0 {
        return Err("Could not create the controller window".into());
    }
    WINDOW.with(|c| c.set(window));
    TASKBAR_CREATED.with(|c| c.set(tray::taskbar_created_message()));
    overlay::set_unveil_target(window);
    covers::set_target(window);

    let store = AppDataStore::new(AppDataStore::default_root());
    crate::log::init(&store.logs_dir());
    crate::win::quiet::init(store.root());
    let mut settings = store.load_settings();
    let mut scene_list = store.load_scenes();
    scenes::normalize(&mut settings, &mut scene_list);
    let activity = if settings.activity_log_enabled { store.load_activity() } else { Vec::new() };

    let mut controller = Controller {
        store,
        applied: settings.clone(),
        settings,
        scenes: scene_list,
        activity,
        current_entry: None,
        hotkeys: HotkeyService::new(window),
        statuses: BTreeMap::new(),
        window,
        idle_fired: false,
        screen_kept_on_at: None,
        screen_was_kept_on: false,
        lock_registered: false,
        previewing: false,
        exiting: false,
        dashboard_request: None,
        dashboard_open: false,
        dashboard_window: 0,
        revision: 0,
        covers: Vec::new(),
        cover_displays: Vec::new(),
        veil_every_display: false,
    };
    controller.apply_hotkeys();
    controller.configure_auto_veil();
    system::apply_startup(controller.settings.start_with_windows);
    controller.save_settings_now();
    controller.save_scenes();

    TRAY.with(|t| *t.borrow_mut() = Some(Tray::new(window)));
    controller.update_tray();

    if !controller.settings.onboarding_completed {
        controller.dashboard_request = Some(DashboardMode::Onboarding);
    } else if !started_with_windows {
        controller.dashboard_request = Some(DashboardMode::Dashboard);
    }
    if controller.has_hotkey_problem() {
        let lang = controller.lang();
        controller.notify(tr(lang, Key::notify_shortcuts_title), tr(lang, Key::notify_shortcuts_message), false);
    }
    let auto_veil = started_with_windows && controller.settings.auto_veil_on_startup && controller.settings.onboarding_completed;
    CONTROLLER.with(|c| *c.borrow_mut() = Some(controller));
    if auto_veil {
        with(|c| c.veil(VeilTrigger::Startup, None));
    }
    Ok(())
}

/// Saves everything and releases shortcuts, tray icon and windows.
pub fn shutdown() {
    with(|c| {
        if overlay::is_veiled() {
            overlay::hide(&c.overlay_options(), true);
            c.end_activity();
        }
        c.save_settings_now();
        c.save_scenes();
        c.hotkeys.unregister_all();
        if c.lock_registered {
            system::register_session_notifications(c.window, false);
        }
    });
    covers::destroy_all();
    TRAY.with(|t| t.borrow_mut().take());
    CONTROLLER.with(|c| c.borrow_mut().take());
    let window = window();
    if window != 0 {
        unsafe {
            DestroyWindow(w::hwnd(window));
        }
    }
}

/// Takes the pending request to open the dashboard (or the welcome tour), if any.
pub fn take_dashboard_request() -> Option<DashboardMode> {
    with(|c| c.dashboard_request.take()).flatten()
}

pub fn is_exiting() -> bool {
    with(|c| c.exiting).unwrap_or(true)
}

// ------------------------------------------------------------------------------- dispatching

fn dispatch(command: Command) {
    PENDING.with(|p| p.borrow_mut().push_back(command));
    process();
}

fn process() {
    loop {
        let Some(command) = PENDING.with(|p| p.borrow_mut().pop_front()) else { return };
        if let Command::TrayMenu = command {
            // Build under the controller, show without it (the menu runs a modal loop).
            let Some(items) = with(|c| c.tray_menu()) else {
                PENDING.with(|p| p.borrow_mut().push_front(command));
                w::set_timer(window(), TIMER_RETRY, 30);
                return;
            };
            if let Some(id) = tray::show_menu(window(), &items) {
                let follow_up = match id {
                    MENU_TOGGLE => Some(Command::Toggle(VeilTrigger::Tray)),
                    MENU_PANIC => Some(Command::Panic),
                    MENU_OPEN => Some(Command::ShowDashboard),
                    MENU_EXIT => Some(Command::Exit),
                    MENU_COVER_ADD => Some(Command::AddCover),
                    n if n >= MENU_SCENE_BASE => with(|c| c.scenes.get((n - MENU_SCENE_BASE) as usize).map(|s| s.id))
                        .flatten()
                        .map(Command::SetActiveScene),
                    _ => None,
                };
                if let Some(follow_up) = follow_up {
                    PENDING.with(|p| p.borrow_mut().push_back(follow_up));
                }
            }
            continue;
        }
        let handled = with(|c| c.handle(command.clone()));
        if handled.is_none() {
            PENDING.with(|p| p.borrow_mut().push_front(command));
            w::set_timer(window(), TIMER_RETRY, 30);
            return;
        }
    }
}

unsafe extern "system" fn wnd_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            if let Some(action) = HotkeyAction::from_id(wp as i32) {
                dispatch(Command::Hotkey(action));
            }
            0
        }
        WM_TRAY => {
            match (lp & 0xFFFF) as u32 {
                NIN_SELECT | NIN_KEYSELECT | NIN_BALLOONUSERCLICK => dispatch(Command::ShowDashboard),
                WM_CONTEXTMENU => dispatch(Command::TrayMenu),
                _ => {}
            }
            0
        }
        WM_TIMER => {
            match wp {
                TIMER_IDLE => dispatch(Command::IdleTick),
                TIMER_SAVE => {
                    w::kill_timer(h as Hwnd, TIMER_SAVE);
                    if with(|c| c.save_settings_now()).is_none() {
                        w::set_timer(h as Hwnd, TIMER_SAVE, 100);
                    }
                }
                TIMER_RETRY => {
                    w::kill_timer(h as Hwnd, TIMER_RETRY);
                    process();
                }
                _ => {}
            }
            0
        }
        WM_APP_SHOW => {
            dispatch(Command::ShowDashboard);
            0
        }
        WM_APP_TOGGLE => {
            dispatch(Command::Toggle(VeilTrigger::Shortcut));
            0
        }
        WM_APP_UNVEIL_REQUEST => {
            dispatch(Command::Unveil);
            0
        }
        WM_APP_COVER_SELECTED => {
            dispatch(Command::CoverSelected);
            0
        }
        WM_APP_COVERED_WINDOW_CLOSED => {
            dispatch(Command::CoveredWindowClosed);
            0
        }
        WM_APP_COVER => {
            dispatch(Command::CoverShortcut);
            0
        }
        WM_APP_EXIT => {
            dispatch(Command::Exit);
            0
        }
        auth::WM_APP_AUTH_RESULT => {
            dispatch(Command::AuthResult { verified: wp != 0, purpose: lp });
            0
        }
        // Older builds stopped the recorder from here; it now stops itself on its own thread.
        WM_APP_STOP_RECORDING => {
            keyhook::stop();
            crate::app::request_repaint();
            0
        }
        WM_DISPLAYCHANGE => {
            dispatch(Command::DisplaysChanged);
            0
        }
        WM_WTSSESSION_CHANGE => {
            if wp as u32 == WTS_SESSION_LOCK {
                dispatch(Command::SessionLocked);
            }
            0
        }
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION => {
            if wp != 0 {
                with(|c| {
                    c.end_activity();
                    c.save_settings_now();
                    c.save_scenes();
                });
            }
            0
        }
        _ if msg != 0 && msg == TASKBAR_CREATED.with(|c| c.get()) => {
            dispatch(Command::TaskbarCreated);
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

const NIN_SELECT: u32 = WM_USER;
const NIN_KEYSELECT: u32 = WM_USER + 1;
const NIN_BALLOONUSERCLICK: u32 = WM_USER + 5;
const WTS_SESSION_LOCK: u32 = 7;
const WM_WTSSESSION_CHANGE: u32 = 0x02B1;

// --------------------------------------------------------------------------------- controller

impl Controller {
    /// The language the interface should use right now.
    pub fn lang(&self) -> Language {
        self.settings.language.resolve(system::system_language())
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Hotkey(HotkeyAction::Toggle) => self.toggle(VeilTrigger::Shortcut),
            Command::Hotkey(HotkeyAction::Panic) | Command::Panic => self.panic(),
            Command::Hotkey(HotkeyAction::NextScene) => self.next_scene(),
            Command::Hotkey(HotkeyAction::Unveil) | Command::Unveil => self.unveil(),
            Command::Hotkey(HotkeyAction::Covers) | Command::CoverShortcut => self.cover_shortcut(),
            Command::Toggle(trigger) => self.toggle(trigger),
            Command::ShowDashboard => self.show_dashboard(),
            Command::SetActiveScene(id) => self.set_active_scene(id),
            Command::AddCover => self.add_cover_area(),
            Command::CoverSelected => self.cover_selected(),
            Command::CoveredWindowClosed => self.covered_window_closed(),
            Command::Exit => self.request_exit(),
            Command::AuthResult { verified, purpose } => self.auth_result(verified, purpose),
            Command::IdleTick => self.idle_tick(),
            Command::SessionLocked => {
                if self.settings.auto_veil_on_lock && !overlay::is_veiled() {
                    self.veil(VeilTrigger::WindowsLock, None);
                }
            }
            Command::DisplaysChanged => self.displays_changed(),
            Command::TaskbarCreated => {
                TRAY.with(|t| {
                    if let Some(t) = t.borrow_mut().as_mut() {
                        t.add();
                    }
                });
                self.update_tray();
            }
            Command::TrayMenu => {}
        }
    }

    // ------------------------------------------------------------------------------- scenes

    pub fn active_scene(&self) -> &PrivacyScene {
        self.scenes.iter().find(|s| s.id == self.settings.active_scene_id).unwrap_or(&self.scenes[0])
    }

    pub fn panic_scene(&self) -> &PrivacyScene {
        self.scenes.iter().find(|s| s.id == self.settings.panic_scene_id).unwrap_or_else(|| self.active_scene())
    }

    pub fn scene(&self, id: Uuid) -> Option<&PrivacyScene> {
        self.scenes.iter().find(|s| s.id == id)
    }

    pub fn add_scene(&mut self, mut scene: PrivacyScene) {
        scene.sanitize();
        self.scenes.push(scene);
        self.scenes_changed();
    }

    /// Saves an edited copy over the scene with the same id.
    pub fn update_scene(&mut self, draft: &PrivacyScene) {
        let Some(target) = self.scenes.iter_mut().find(|s| s.id == draft.id) else { return };
        let old_image = target.image_path.clone();
        target.copy_look_from(draft);
        target.sanitize();
        let updated = target.clone();
        self.scenes_changed();
        self.delete_image_if_unused(old_image.as_deref());
        if overlay::scene().is_some_and(|s| s.id == updated.id) {
            overlay::switch_scene(&updated);
        }
    }

    pub fn delete_scene(&mut self, id: Uuid) -> bool {
        // The two built-in looks always stay.
        let Some(index) = self.scenes.iter().position(|s| s.id == id && !s.is_built_in) else { return false };
        let removed = self.scenes.remove(index);
        scenes::normalize(&mut self.settings, &mut self.scenes);
        self.delete_image_if_unused(removed.image_path.as_deref());
        self.scenes_changed();
        self.sync_settings();
        true
    }

    pub fn duplicate_scene(&mut self, id: Uuid) {
        let lang = self.lang();
        if let Some(copy) = self.scene(id).map(|scene| scene.duplicate(lang)) {
            self.add_scene(copy);
        }
    }

    pub fn delete_image_if_unused(&self, path: Option<&str>) {
        let Some(path) = path else { return };
        if !self.store.is_managed_image(Some(path)) || self.scenes.iter().any(|s| s.image_path.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(path))) {
            return;
        }
        if let Err(e) = std::fs::remove_file(path) {
            crate::log::error("Removing an unused image failed", &e.to_string());
        }
    }

    fn scenes_changed(&mut self) {
        self.revision += 1;
        self.save_scenes();
        self.update_tray();
    }

    // ---------------------------------------------------------------------------- cover areas

    /// The cover shortcut (Ctrl+Alt+B). With nothing covered it lets the user choose a fresh part of
    /// the screen; otherwise it removes every cover. This is the only way to remove covers: they
    /// can't be moved, clicked away or closed. Pressed while choosing, it cancels the choice.
    pub fn cover_shortcut(&mut self) {
        if covers::is_selecting() {
            covers::cancel_selection();
        } else if !self.covers.is_empty() {
            self.covers.clear();
            crate::log::info("Covers removed with the shortcut.");
            self.refresh_covers();
            self.update_tray();
            crate::app::request_repaint();
        } else {
            self.add_cover_area();
        }
    }

    /// Lets the user drag out a part of the screen to cover, next to any existing covers (tray menu,
    /// dashboard).
    pub fn add_cover_area(&mut self) {
        let lang = self.lang();
        if !covers::start_selection(lang) {
            self.notify(tr(lang, Key::notify_cover_failed_title), tr(lang, Key::notify_cover_failed_message), true);
        }
    }

    /// Makes the cover windows match `self.covers`.
    fn refresh_covers(&self) {
        let style = covers::BlurStyle::from_scenes(&self.scenes, self.settings.active_scene_id);
        covers::sync(&self.covers, &style);
        self.update_guard();
    }

    /// Windows moves and resizes windows when the resolution, scaling or set of displays changes, so
    /// a cover can end up beside what it was hiding. Nobody can tell where that went, so the whole
    /// screen is veiled instead and the user chooses the area again.
    fn displays_changed(&mut self) {
        // Windows also sends this when nothing moved (color depth, waking up): then the cover still fits.
        // Covers that follow a window move along with it.
        let misplaced = self.covers.iter().any(|c| c.window.is_none()) && monitors::monitors() != self.cover_displays;
        self.veil_every_display |= misplaced;
        if overlay::is_veiled() {
            overlay::rebuild(&self.overlay_options());
            self.veil_changed();
        } else if misplaced {
            self.veil(VeilTrigger::DisplayChange, None);
        }
        // If the veil couldn't be shown, a misplaced cover is still better than none.
        if misplaced && overlay::is_veiled() {
            crate::log::info("The displays changed, so the covers were replaced by the veil.");
            self.covers.retain(|c| c.window.is_some());
            self.refresh_covers();
            let lang = self.lang();
            let again = self.settings.covers_hotkey.map_or_else(|| tr(lang, Key::covers_fallback_shortcut).to_string(), |g| g.to_string());
            let message = i18n::trf(lang, Key::notify_displays_message, &[("shortcut", &again)]);
            self.notify(tr(lang, Key::notify_displays_title), &message, true);
            self.update_tray();
        }
    }

    fn covered_window_closed(&mut self) {
        let before = self.covers.len();
        self.covers.retain(|c| c.window.is_none_or(w::is_window));
        if self.covers.len() == before {
            return;
        }
        crate::log::info("A covered window was closed, so its cover is gone.");
        self.refresh_covers();
        self.update_tray();
        let lang = self.lang();
        self.notify(tr(lang, Key::notify_window_closed_title), tr(lang, Key::notify_window_closed_message), false);
        crate::app::request_repaint();
    }

    fn cover_selected(&mut self) {
        let chosen = covers::take_selection();
        crate::log::info(&format!("Cover selection finished (area: {}, already covered: {}).", chosen.is_some(), self.covers.len()));
        if let Some(Choice { rect, window }) = chosen {
            match window {
                // Already covered: the cover that is there keeps following it.
                Some(window) if self.covers.iter().any(|c| c.window == Some(window)) => {}
                Some(window) => self.covers.push(CoverArea::following(window, rect.x, rect.y, rect.width, rect.height)),
                None => self.covers.push(CoverArea::new(rect.x, rect.y, rect.width, rect.height, self.settings.cover_look)),
            }
            self.cover_displays = monitors::monitors();
            self.refresh_covers();
            self.update_tray();
        }
        if self.dashboard_open {
            crate::app::focus_dashboard();
        }
        crate::app::request_repaint();
    }

    pub fn save_scenes(&self) {
        if let Err(e) = self.store.save_scenes(&self.scenes) {
            crate::log::error("Saving scenes failed", &e.to_string());
        }
    }

    // --------------------------------------------------------------------------------- veil

    pub fn is_veiled(&self) -> bool {
        overlay::is_veiled()
    }

    pub fn toggle(&mut self, trigger: VeilTrigger) {
        if overlay::is_veiled() {
            self.unveil();
        } else {
            self.veil(trigger, None);
        }
    }

    pub fn panic(&mut self) {
        self.veil(VeilTrigger::Panic, None);
    }

    pub fn veil(&mut self, trigger: VeilTrigger, scene: Option<PrivacyScene>) {
        let scene = scene.unwrap_or_else(|| if trigger == VeilTrigger::Panic { self.panic_scene().clone() } else { self.active_scene().clone() });
        if overlay::is_veiled() {
            if overlay::scene().as_ref() != Some(&scene) {
                overlay::switch_scene(&scene);
                self.rename_current_entry(&scene.name);
                self.veil_changed();
            }
            if trigger != VeilTrigger::Preview {
                self.previewing = false;
            }
            return;
        }

        let options = self.overlay_options();
        if let Err(e) = overlay::show(&scene, &options, trigger == VeilTrigger::Panic) {
            crate::log::error("Showing the veil failed", &e);
            overlay::hide(&options, true);
            let lang = self.lang();
            self.notify(tr(lang, Key::notify_veil_failed_title), tr(lang, Key::notify_veil_failed_message), true);
            self.veil_changed();
            return;
        }

        self.previewing = trigger == VeilTrigger::Preview;
        self.start_activity(&scene, trigger);
        let lang = self.lang();
        let reason = match trigger {
            VeilTrigger::Idle => Some(i18n::trf(lang, Key::notify_auto_reason_idle, &[("mins", &self.settings.idle_minutes.to_string())])),
            VeilTrigger::WindowsLock => Some(tr(lang, Key::notify_auto_reason_lock).to_string()),
            VeilTrigger::Startup => Some(tr(lang, Key::notify_auto_reason_startup).to_string()),
            _ => None,
        };
        if let Some(reason) = reason {
            let message = i18n::trf(lang, Key::notify_auto_message, &[("reason", &reason)]);
            self.notify(tr(lang, Key::notify_auto_title), &message, false);
        }
        self.veil_changed();
    }

    pub fn unveil(&mut self) {
        if !overlay::is_veiled() {
            return;
        }
        overlay::hide(&self.overlay_options(), false);
        self.previewing = false;
        self.veil_every_display = false;
        self.end_activity();
        self.veil_changed();
    }

    /// Shows any scene (even an unsaved draft) full screen without recording it as a session.
    pub fn preview(&mut self, scene: &PrivacyScene) {
        if overlay::is_veiled() {
            overlay::switch_scene(scene);
            self.veil_changed();
        } else {
            self.veil(VeilTrigger::Preview, Some(scene.clone()));
        }
    }

    pub fn next_scene(&mut self) {
        if let Some(next) = scenes::next(&self.scenes, self.active_scene().id).map(|s| s.id) {
            self.set_active_scene(next);
        }
    }

    pub fn set_active_scene(&mut self, id: Uuid) {
        if self.scene(id).is_none() {
            return;
        }
        self.settings.active_scene_id = id;
        self.sync_settings();
    }

    pub fn overlay_options(&self) -> OverlayOptions {
        let toggle_works = self.status(HotkeyAction::Toggle) == HotkeyStatus::Active;
        let unveil_works = self.status(HotkeyAction::Unveil) == HotkeyStatus::Active;
        let shortcut = if toggle_works { self.settings.toggle_hotkey } else if unveil_works { self.settings.unveil_hotkey } else { None };
        let lang = self.lang();
        let (hint, persistent) = match shortcut {
            // Without a working shortcut, always offer a visible, reliable way out.
            None => (Some(tr(lang, Key::overlay_hint_double_click).to_string()), true),
            Some(g) if self.settings.show_unveil_hint => (Some(i18n::trf(lang, Key::overlay_hint_press, &[("gesture", &g.to_string())])), false),
            Some(_) => (None, false),
        };
        OverlayOptions {
            animations: self.settings.animations_enabled,
            transition_ms: self.settings.transition_milliseconds.max(1) as u32,
            hint_text: hint,
            hint_persistent: persistent,
            double_click_to_unveil: self.settings.double_click_to_unveil || shortcut.is_none(),
            hide_cursor: self.settings.hide_cursor_while_veiled,
            cover_all_monitors: self.settings.cover_all_monitors || self.veil_every_display,
            toggle_gesture: self.settings.toggle_hotkey,
            unveil_gesture: self.settings.unveil_hotkey,
        }
    }

    /// Keeps Task View and Alt+Tab from showing what the veil or the cover hides.
    fn update_guard(&self) {
        let s = &self.settings;
        let own: Vec<HotkeyGesture> =
            [s.toggle_hotkey, s.unveil_hotkey, s.panic_hotkey, s.next_scene_hotkey, s.covers_hotkey].into_iter().flatten().collect();
        let mode = if overlay::is_veiled() {
            veil_guard::GuardMode::Veil
        } else if !self.covers.is_empty() {
            veil_guard::GuardMode::Cover
        } else {
            veil_guard::GuardMode::Off
        };
        crate::win::guard::set(mode, &own);
        // Without animations, a Task View opened by a touchpad swipe vanishes in ~30 ms, not ~400.
        crate::win::quiet::set(mode != veil_guard::GuardMode::Off);
    }

    fn veil_changed(&mut self) {
        self.update_guard();
        self.update_tray();
        crate::app::request_repaint();
    }

    fn update_tray(&self) {
        let lang = self.lang();
        let text = match overlay::scene() {
            Some(scene) if overlay::is_veiled() => i18n::trf(lang, Key::tray_veiled, &[("scene", &scene_name(&scene, lang))]),
            _ => tr(lang, Key::tray_visible).to_string(),
        };
        tray_tooltip(&text.chars().take(127).collect::<String>());
    }

    fn tray_menu(&self) -> Vec<MenuItem> {
        let lang = self.lang();
        let veiled = overlay::is_veiled();
        let active = self.active_scene().id;
        let mut items = vec![
            MenuItem::Action {
                id: MENU_TOGGLE,
                text: tr(lang, if veiled { Key::tray_unveil } else { Key::tray_veil }).into(),
                shortcut: self.settings.toggle_hotkey.map(|g| g.to_string()),
                bold: true,
                checked: false,
            },
            MenuItem::Action {
                id: MENU_PANIC,
                text: tr(lang, Key::tray_panic).into(),
                shortcut: self.settings.panic_hotkey.map(|g| g.to_string()),
                bold: false,
                checked: false,
            },
            MenuItem::Separator,
        ];
        let cover_shortcut = self.settings.covers_hotkey.map(|g| g.to_string());
        if self.covers.is_empty() {
            items.push(MenuItem::Action { id: MENU_COVER_ADD, text: tr(lang, Key::tray_cover_part).into(), shortcut: cover_shortcut, bold: false, checked: false });
        } else {
            items.push(MenuItem::Action { id: MENU_COVER_ADD, text: tr(lang, Key::tray_cover_another).into(), shortcut: None, bold: false, checked: false });
            // Only the shortcut removes covers, so the menu just says how.
            items.push(MenuItem::Note { text: tr(lang, Key::tray_uncover_with).into(), shortcut: cover_shortcut });
        }
        items.extend([
            MenuItem::Separator,
            MenuItem::Submenu {
                text: tr(lang, Key::tray_scene).into(),
                items: self
                    .scenes
                    .iter()
                    .enumerate()
                    .map(|(i, s)| MenuItem::Action {
                        id: MENU_SCENE_BASE + i as u32,
                        text: scene_name(s, lang).replace('&', "&&"),
                        shortcut: None,
                        bold: false,
                        checked: s.id == active,
                    })
                    .collect(),
            },
            MenuItem::Separator,
            MenuItem::Action { id: MENU_OPEN, text: tr(lang, Key::tray_open).into(), shortcut: None, bold: false, checked: false },
            MenuItem::Action { id: MENU_EXIT, text: tr(lang, Key::tray_exit).into(), shortcut: None, bold: false, checked: false },
        ]);
        items
    }

    pub fn notify(&self, title: &str, message: &str, force: bool) {
        if force || self.settings.show_notifications {
            tray_notify(title, message);
        }
    }

    // ------------------------------------------------------------------------------ activity

    fn start_activity(&mut self, scene: &PrivacyScene, trigger: VeilTrigger) {
        if !self.settings.activity_log_enabled || trigger == VeilTrigger::Preview {
            self.current_entry = None;
            return;
        }
        let entry = ActivityEntry::start(&scene.name, trigger);
        self.current_entry = Some(entry.id);
        self.activity.insert(0, entry);
        self.activity.truncate(MAX_ACTIVITY_ENTRIES);
        self.save_activity();
    }

    fn rename_current_entry(&mut self, name: &str) {
        if let Some(id) = self.current_entry {
            if let Some(entry) = self.activity.iter_mut().find(|e| e.id == id) {
                entry.scene_name = name.to_string();
                self.save_activity();
            }
        }
    }

    fn end_activity(&mut self) {
        let Some(id) = self.current_entry.take() else { return };
        if let Some(entry) = self.activity.iter_mut().find(|e| e.id == id) {
            entry.ended_at = Some(now());
        }
        self.save_activity();
    }

    pub fn clear_activity(&mut self) {
        self.activity.clear();
        self.current_entry = None;
        self.save_activity();
    }

    fn save_activity(&self) {
        if let Err(e) = self.store.save_activity(&self.activity) {
            crate::log::error("Saving activity failed", &e.to_string());
        }
    }

    // ------------------------------------------------------------------------------ settings

    /// Applies side effects of any settings the dashboard changed, and schedules a save.
    pub fn sync_settings(&mut self) {
        self.settings.sanitize();
        if self.settings == self.applied {
            return;
        }
        let old = std::mem::replace(&mut self.applied, self.settings.clone());
        // A copy, so the side effects below can borrow `self` mutably.
        let new = self.settings.clone();
        if old.start_with_windows != new.start_with_windows {
            system::apply_startup(new.start_with_windows);
        }
        if old.hide_app_from_capture != new.hide_app_from_capture {
            self.apply_capture_protection();
        }
        if (old.auto_veil_on_idle, old.auto_veil_on_lock, old.idle_minutes) != (new.auto_veil_on_idle, new.auto_veil_on_lock, new.idle_minutes) {
            self.configure_auto_veil();
        }
        if old.active_scene_id != new.active_scene_id {
            let scene = self.active_scene().clone();
            if overlay::is_veiled() && overlay::scene().is_none_or(|s| s.id != scene.id) {
                overlay::switch_scene(&scene);
                self.rename_current_entry(&scene.name);
                self.veil_changed();
            }
            self.update_tray();
        }
        if old.activity_log_enabled && !new.activity_log_enabled {
            self.current_entry = None;
        }
        if old.language != new.language {
            if overlay::is_veiled() {
                overlay::rebuild(&self.overlay_options());
            }
            self.update_tray();
            crate::app::request_repaint();
        }
        let hotkeys_changed = HotkeyAction::ALL.iter().any(|a| old.hotkey(*a) != new.hotkey(*a));
        if hotkeys_changed && !keyhook::is_recording() {
            self.apply_hotkeys();
        }
        w::set_timer(self.window, TIMER_SAVE, 400);
    }

    pub fn save_settings_now(&self) {
        if let Err(e) = self.store.save_settings(&self.settings) {
            crate::log::error("Saving settings failed", &e.to_string());
        }
    }

    pub fn reset_settings(&mut self) {
        self.settings = AppSettings {
            onboarding_completed: true,
            tray_tip_shown: self.settings.tray_tip_shown,
            active_scene_id: self.settings.active_scene_id,
            panic_scene_id: self.settings.panic_scene_id,
            ..Default::default()
        };
        scenes::normalize(&mut self.settings, &mut self.scenes);
        self.sync_settings();
        self.apply_hotkeys();
        self.save_settings_now();
    }

    // ----------------------------------------------------------------------------- shortcuts

    pub fn apply_hotkeys(&mut self) {
        let gestures: Vec<_> = HotkeyAction::ALL.iter().map(|a| (*a, self.settings.hotkey(*a))).collect();
        self.statuses = self.hotkeys.apply(&gestures);
        self.update_tray();
    }

    /// Temporarily releases all shortcuts (while the user records a new one).
    pub fn suspend_hotkeys(&mut self) {
        self.hotkeys.unregister_all();
    }

    pub fn status(&self, action: HotkeyAction) -> HotkeyStatus {
        self.statuses.get(&action).copied().unwrap_or(HotkeyStatus::Off)
    }

    pub fn has_hotkey_problem(&self) -> bool {
        self.statuses.values().any(|s| *s == HotkeyStatus::Unavailable)
    }

    // ----------------------------------------------------------------------------- auto-veil

    fn configure_auto_veil(&mut self) {
        if self.settings.auto_veil_on_idle {
            w::set_timer(self.window, TIMER_IDLE, 5000);
        } else {
            w::kill_timer(self.window, TIMER_IDLE);
            self.idle_fired = false;
        }
        if self.settings.auto_veil_on_lock != self.lock_registered {
            system::register_session_notifications(self.window, self.settings.auto_veil_on_lock);
            self.lock_registered = self.settings.auto_veil_on_lock;
        }
    }

    fn idle_tick(&mut self) {
        if !self.settings.auto_veil_on_idle {
            return;
        }
        // Watching a video isn't stepping away: while one keeps the screen on, the away time starts
        // again, so Auto-Veil only counts the time after it stops.
        let now = Instant::now();
        let kept_on = self.settings.pause_auto_veil_during_video && system::screen_kept_on();
        if kept_on != std::mem::replace(&mut self.screen_was_kept_on, kept_on) {
            crate::log::info(if kept_on {
                "Auto-Veil is waiting: a video or a full-screen app is keeping the screen on."
            } else {
                "Nothing keeps the screen on any more; Auto-Veil counts the time away from now."
            });
        }
        if kept_on {
            self.screen_kept_on_at = Some(now);
        } else if !self.settings.pause_auto_veil_during_video {
            self.screen_kept_on_at = None;
        }
        let away = time_away(system::idle_time(), self.screen_kept_on_at.map(|t| now.duration_since(t)));
        if away >= Duration::from_secs(self.settings.idle_minutes as u64 * 60) {
            if !self.idle_fired && !overlay::is_veiled() {
                self.idle_fired = true;
                self.veil(VeilTrigger::Idle, None);
            }
        } else {
            self.idle_fired = false;
        }
    }

    // ------------------------------------------------------------------------------- windows

    pub fn show_dashboard(&mut self) {
        if self.dashboard_open {
            crate::app::focus_dashboard();
        } else if self.dashboard_request.is_none() {
            self.dashboard_request = Some(if self.settings.onboarding_completed { DashboardMode::Dashboard } else { DashboardMode::Onboarding });
            w::wake_pump();
        }
    }

    /// Reopens the dashboard once the current window (the welcome tour) has closed.
    pub fn show_dashboard_after_close(&mut self) {
        self.dashboard_request = Some(DashboardMode::Dashboard);
    }

    /// Called when the dashboard window has been created (or closed: `0`).
    pub fn set_dashboard_window(&mut self, window: Hwnd) {
        self.dashboard_window = window;
        self.dashboard_open = window != 0;
        self.apply_capture_protection();
    }

    pub fn apply_capture_protection(&self) {
        if self.dashboard_window != 0 {
            capture::set_excluded(self.dashboard_window, self.settings.hide_app_from_capture);
        }
    }

    pub fn notify_closed_to_tray(&mut self) {
        if self.settings.tray_tip_shown {
            return;
        }
        self.settings.tray_tip_shown = true;
        self.sync_settings();
        let lang = self.lang();
        let shortcut = match self.settings.toggle_hotkey {
            Some(g) => i18n::trf(lang, Key::notify_tray_press, &[("gesture", &g.to_string())]),
            None => tr(lang, Key::notify_tray_use_icon).to_string(),
        };
        let message = i18n::trf(lang, Key::notify_tray_message, &[("shortcut", &shortcut)]);
        self.notify(tr(lang, Key::notify_tray_title), &message, true);
    }

    /// Closes ScreenVeil, first asking for the owner's Windows PIN or password if that protection
    /// is on, so nobody else can quit it from the tray.
    pub fn request_exit(&mut self) {
        if self.exiting {
            return;
        }
        if self.settings.ask_password_to_exit {
            let message = tr(self.lang(), Key::auth_exit_message);
            self.confirm_owner(AUTH_EXIT, message);
        } else {
            self.exit();
        }
    }

    /// Turns off the exit protection, after confirming it's the owner.
    pub fn request_turn_off_exit_protection(&mut self) {
        if self.settings.ask_password_to_exit {
            let message = tr(self.lang(), Key::auth_turn_off_message);
            self.confirm_owner(AUTH_TURN_OFF_PROTECTION, message);
        }
    }

    fn confirm_owner(&self, purpose: isize, message: &str) {
        // The prompt belongs to the dashboard when it's open, so it appears in front of it.
        let owner = if self.dashboard_window != 0 { self.dashboard_window } else { self.window };
        auth::request(owner, self.window, purpose, message);
    }

    fn auth_result(&mut self, verified: bool, purpose: isize) {
        if !verified {
            return;
        }
        match purpose {
            AUTH_EXIT => self.exit(),
            AUTH_TURN_OFF_PROTECTION => {
                self.settings.ask_password_to_exit = false;
                self.sync_settings();
                crate::app::request_repaint();
            }
            _ => {}
        }
    }

    /// Closes ScreenVeil right away. Use `request_exit` for anything the user starts.
    pub fn exit(&mut self) {
        if self.exiting {
            return;
        }
        self.exiting = true;
        if overlay::is_veiled() {
            overlay::hide(&self.overlay_options(), true);
            self.end_activity();
        }
        crate::win::guard::set(veil_guard::GuardMode::Off, &[]);
        crate::win::quiet::restore_now();
        w::kill_timer(self.window, TIMER_SAVE);
        self.save_settings_now();
        self.save_scenes();
        crate::app::close_dashboard();
        w::wake_pump();
        unsafe {
            PostMessageW(w::hwnd(self.window), WM_NULL, 0, 0);
        }
    }
}
