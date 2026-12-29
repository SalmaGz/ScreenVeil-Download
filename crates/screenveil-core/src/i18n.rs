//! Every user-visible string, in English and Simplified Chinese.
//!
//! Add a language by adding a variant to `Language` and one arm to every entry below; the
//! compiler reports each missing translation.

use serde::{Deserialize, Serialize};

/// A language the interface can be shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    English,
    Chinese,
}

/// The language preference stored in settings. `System` follows Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum UiLanguage {
    #[default]
    System,
    English,
    Chinese,
}

impl UiLanguage {
    pub fn resolve(self, system: Language) -> Language {
        match self {
            Self::System => system,
            Self::English => Language::English,
            Self::Chinese => Language::Chinese,
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::System => tr(lang, Key::lang_system),
            Self::English => tr(lang, Key::lang_english),
            Self::Chinese => tr(lang, Key::lang_chinese),
        }
    }
}

macro_rules! texts {
    ($($name:ident => ($en:literal, $zh:literal)),* $(,)?) => {
        /// One piece of interface text.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[allow(non_camel_case_types)]
        pub enum Key { $($name),* }

        pub const ALL: &[Key] = &[$(Key::$name),*];

        /// The text for `key` in `lang`.
        pub fn tr(lang: Language, key: Key) -> &'static str {
            match key {
                $(Key::$name => match lang {
                    Language::English => $en,
                    Language::Chinese => $zh,
                }),*
            }
        }
    };
}

impl Language {
    pub const ALL: [Language; 2] = [Self::English, Self::Chinese];
}

texts! {
    // --------------------------------------------------------------------------- generic
    lang_system => ("Same as Windows", "跟随 Windows"),
    lang_english => ("English", "English"),
    lang_chinese => ("简体中文", "简体中文"),
    tagline => ("Your screen. Your space. Your privacy.", "你的屏幕，你的空间，你的隐私。"),
    not_set => ("Not set", "未设置"),
    common_got_it => ("Got it", "知道了"),
    list_separator => (" and ", "、"),
    list_comma => (", ", "、"),
    unit_min => (" min", " 分钟"),
    display_one => ("1 display", "1 台显示器"),
    display_many => ("{count} displays", "{count} 台显示器"),
    duration_secs => ("{secs} s", "{secs} 秒"),
    duration_mins => ("{mins} min", "{mins} 分钟"),
    duration_hm => ("{hours} h {mins} min", "{hours} 小时 {mins} 分钟"),

    // ----------------------------------------------------------------------------- core
    builtin_frosted_glass => ("Frosted Glass", "毛玻璃"),
    builtin_laptop_wallpaper => ("Laptop Wallpaper", "笔记本壁纸"),
    scene_style_blur => ("Blur", "模糊"),
    scene_style_solid => ("Solid color", "纯色"),
    scene_style_gradient => ("Gradient", "渐变"),
    scene_style_image => ("Picture", "图片"),
    scene_style_desktop => ("Laptop wallpaper", "笔记本壁纸"),
    cover_look_blur => ("Blur", "模糊"),
    cover_look_wallpaper => ("Laptop wallpaper", "笔记本壁纸"),
    blur_slight => ("Slight", "轻微"),
    blur_medium => ("Medium", "中等"),
    blur_strong => ("Strong", "强"),
    blur_complete => ("Complete", "完全"),
    decoration_none => ("None", "无"),
    decoration_clouds => ("Clouds", "云朵"),
    decoration_stars => ("Stars", "星星"),
    decoration_sparkles => ("Sparkles", "闪光"),
    decoration_notebook => ("Notebook", "笔记本"),
    decoration_document => ("Document", "文档"),
    transition_instant => ("Instant", "立即"),
    transition_fade => ("Fade", "淡入淡出"),
    transition_curtain => ("Curtain", "幕布"),
    transition_bloom => ("Bloom", "绽放"),
    theme_blush => ("Blush", "腮红"),
    theme_lavender => ("Lavender", "薰衣草"),
    theme_cream => ("Cream", "奶油"),
    theme_midnight => ("Midnight", "午夜"),
    theme_black => ("Black", "黑色"),
    theme_white => ("White", "白色"),
    summary_blur => ("{level} blur", "模糊（{level}）"),
    scene_copy_name => ("{name} (copy)", "{name}（副本）"),
    scene_new_name => ("New scene", "新场景"),
    scene_my_name => ("My scene", "我的场景"),
    message_break => ("Taking a little break.", "休息一下。"),
    message_focus => ("Focus mode activated.", "专注模式已开启。"),
    message_nothing => ("Nothing to see here.", "这里没什么可看的。"),
    message_brb => ("Be right back.", "马上回来。"),
    message_dnd => ("Do not disturb.", "请勿打扰。"),
    trigger_shortcut => ("Shortcut", "快捷键"),
    trigger_dashboard => ("Dashboard", "仪表盘"),
    trigger_tray => ("Tray", "托盘"),
    trigger_panic => ("Panic", "紧急"),
    trigger_windows_lock => ("Windows lock", "Windows 锁定"),
    trigger_idle => ("Idle", "空闲"),
    trigger_startup => ("Startup", "启动"),
    trigger_display_change => ("Displays changed", "显示器变更"),
    trigger_preview => ("Preview", "预览"),
    hotkey_toggle_name => ("Veil / unveil", "遮罩 / 取消遮罩"),
    hotkey_panic_name => ("Panic veil", "紧急遮罩"),
    hotkey_next_name => ("Next scene", "下一个场景"),
    hotkey_unveil_name => ("Unveil only", "仅取消遮罩"),
    hotkey_covers_name => ("Cover part of the screen", "遮盖屏幕的一部分"),
    hotkey_toggle_noun => ("veil", "遮罩"),
    hotkey_panic_noun => ("panic", "紧急遮罩"),
    hotkey_next_noun => ("next-scene", "切换场景"),
    hotkey_unveil_noun => ("unveil", "取消遮罩"),
    hotkey_covers_noun => ("cover", "区域遮盖"),
    hotkey_err_unsupported => ("That key isn't supported for shortcuts.", "该按键不支持用于快捷键。"),
    hotkey_err_modifier => ("Finish the shortcut with a regular key, like a letter.", "请用一个普通按键结束快捷键，例如字母键。"),
    hotkey_err_weak => ("Add Ctrl, Alt or Win so the shortcut doesn't interfere with typing.", "请加上 Ctrl、Alt 或 Win，以免影响正常打字。"),

    // ------------------------------------------------------------------------------ ui
    page_home => ("Home", "首页"),
    page_scenes => ("Privacy scenes", "隐私场景"),
    page_covers => ("Cover areas", "遮盖区域"),
    page_shortcuts => ("Shortcuts", "快捷键"),
    page_auto_veil => ("Auto-Veil", "自动遮罩"),
    page_protection => ("Protection", "保护"),
    page_appearance => ("Appearance", "外观"),
    page_activity => ("Activity", "活动"),
    page_general => ("General", "通用"),
    dialog_cancel => ("Cancel", "取消"),
    dialog_discard_title => ("Discard your changes?", "放弃更改？"),
    dialog_discard_message => ("This scene has changes that haven't been saved.", "这个场景有尚未保存的更改。"),
    dialog_discard_confirm => ("Discard", "放弃"),
    sidebar_screen_veiled => ("Screen veiled", "屏幕已遮罩"),
    sidebar_screen_visible => ("Screen visible", "屏幕可见"),

    // ---------------------------------------------------------------------------- home
    home_title => ("Home", "首页"),
    home_subtitle => ("Your privacy curtain, one shortcut away.", "一键拉上你的隐私窗帘。"),
    home_shortcut_conflict => ("Another app is already using your {shortcuts} shortcut. Pick a different combination.", "其他应用已占用你的{shortcuts}快捷键，请换一个组合。"),
    home_fix_shortcuts => ("Fix shortcuts", "修复快捷键"),
    home_unveil => ("Unveil", "取消遮罩"),
    home_veil => ("Veil my screen", "遮罩屏幕"),
    home_state_veiled => ("Your screen is veiled", "屏幕已遮罩"),
    home_state_visible => ("Your screen is visible", "屏幕可见"),
    home_veiled_detail => ("{scene} · {displays}", "{scene} · {displays}"),
    home_ready => ("Ready to veil {target} with “{scene}”", "已准备好用“{scene}”遮罩{target}"),
    home_main_display => ("your main display", "主显示器"),
    home_veil_unveil_label => ("Veil / unveil", "遮罩 / 取消遮罩"),
    home_panic_button => ("⚡ Panic veil", "⚡ 紧急遮罩"),
    home_panic_hint => ("Instantly shows “{scene}”, no animation.", "立即显示“{scene}”，无动画。"),
    home_preview => ("Preview full screen", "全屏预览"),
    home_current_scene => ("Current scene", "当前场景"),
    home_manage_scenes => ("Manage scenes →", "管理场景 →"),
    home_covers_title => ("Cover areas", "遮盖区域"),
    home_covers_covered => ("Part of your screen is covered. Press {shortcut} to uncover it.", "屏幕的一部分已被遮盖。按 {shortcut} 取消遮盖。"),
    home_covers_idle => ("Hide just part of the screen and keep working with the rest.", "只隐藏屏幕的一部分，其余区域照常使用。"),
    home_more => ("More", "更多"),
    home_cover_add => ("+ Cover an area", "+ 遮盖区域"),
    home_cover_another => ("+ Cover another", "+ 再遮盖一处"),
    home_auto_lock => ("on lock", "锁定时"),
    home_auto_idle => ("after {mins} min idle", "空闲 {mins} 分钟后"),
    home_auto_startup => ("at startup", "启动时"),
    home_displays_title => ("Displays", "显示器"),
    home_displays_detail => ("{displays} connected · {coverage}", "已连接 {displays} · {coverage}"),
    home_all_covered => ("all covered", "全部遮罩"),
    home_main_only => ("main display only", "仅主显示器"),
    home_auto_veil_title => ("Auto-Veil", "自动遮罩"),
    home_auto_veil_off => ("Auto-Veil is off", "自动遮罩已关闭"),
    home_auto_veil_on => ("Auto-Veil {triggers}", "自动遮罩：{triggers}"),
    home_protection_title => ("Protection", "保护"),
    home_protection_hidden => ("ScreenVeil's windows are hidden from captures", "已从截图中隐藏 ScreenVeil 的窗口"),
    home_protection_shown => ("Veil shows in full-screen captures", "遮罩会出现在全屏截图中"),

    // -------------------------------------------------------------------------- scenes
    scenes_title => ("Privacy scenes", "隐私场景"),
    scenes_subtitle => ("What people see while your screen is veiled: a soft blur, or your laptop's own wallpaper.", "屏幕遮罩时别人看到的内容：柔和的模糊，或笔记本自带的壁纸。"),
    scenes_new => ("+ New scene", "+ 新场景"),
    scene_active => ("Active", "使用中"),
    scene_use => ("Use this scene", "使用此场景"),
    scene_panic_badge_tip => ("Used by the panic shortcut", "紧急快捷键使用的场景"),
    scene_preview_tip => ("Preview full screen", "全屏预览"),
    scene_edit => ("Edit", "编辑"),
    scene_edit_tip => ("Edit this scene", "编辑此场景"),
    scene_duplicate => ("Duplicate", "复制"),
    scene_make_panic_tip => ("Use for the panic shortcut", "设为紧急场景"),
    scene_delete => ("Delete", "删除"),
    scene_delete_title => ("Delete “{name}”?", "删除“{name}”？"),
    scene_delete_message => ("This scene will be removed from ScreenVeil.", "此场景将从 ScreenVeil 中移除。"),
    scene_delete_confirm => ("Delete", "删除"),

    // -------------------------------------------------------------------------- covers
    covers_title => ("Cover areas", "遮盖区域"),
    covers_subtitle => ("Hide one part of your screen (a chat, an email, a document) and keep working with the rest.", "遮住屏幕的一部分（聊天、邮件、文档），其余区域照常使用。"),
    covers_fallback_shortcut => ("your cover shortcut", "你的遮盖快捷键"),
    covers_part_one => ("Part of your screen is covered", "屏幕的一部分已被遮盖"),
    covers_part_many => ("{count} parts of your screen are covered", "已遮盖屏幕上的 {count} 处区域"),
    covers_covered_hint => ("Press {shortcut} to uncover everything. Nothing else can remove a cover, not even a click. You can also cover another part.", "按 {shortcut} 可取消全部遮盖。除此之外任何操作都无法移除遮盖，点击也不行。你也可以再遮盖一处。"),
    covers_nothing => ("Nothing is covered", "没有任何遮盖"),
    covers_idle_hint => ("Press {shortcut} (or click the button), then drag over the part of the screen you want to hide: any place, any size, on any monitor.", "按 {shortcut}（或点击按钮），然后在屏幕上拖出你想隐藏的区域：任意位置、任意大小、任意显示器。"),
    covers_shortcut_label => ("Shortcut", "快捷键"),
    covers_look_title => ("Look of new covers", "新遮盖的外观"),
    covers_look_desc => ("Blur shows a soft, unreadable version of what's underneath. Laptop wallpaper shows that part of your wallpaper, so it looks like empty desktop. A cover that follows a window is always a blur.", "模糊会显示下方内容的柔和不可读版本。笔记本壁纸会显示壁纸的对应部分，看起来像空桌面。跟随窗口的遮盖始终是模糊。"),
    covers_how_title => ("How it works", "使用说明"),
    covers_how_1 => ("• Press {shortcut} and drag over the part you want hidden. Esc cancels.", "• 按 {shortcut} 并拖过要隐藏的区域，按 Esc 取消。"),
    covers_how_2 => ("• The cover is locked: it can't be moved, resized, clicked or closed, so nobody else can lift it either.", "• 遮盖已锁定：无法移动、缩放、点击或关闭，别人也无法取消。"),
    covers_how_3 => ("• Click a window instead of dragging to cover that window. The cover moves, resizes and minimizes with it.", "• 不拖动而改为点击窗口，可遮盖该窗口；遮盖会随窗口移动、缩放和最小化。"),
    covers_how_4 => ("• Need more than one? Use “+ Cover another” here, or the tray menu.", "• 需要多处遮盖？点击这里的“+ 再遮盖一处”或使用托盘菜单。"),
    covers_how_5 => ("• Press {shortcut} again to uncover everything. The next press lets you choose a new part; old covers never come back.", "• 再次按 {shortcut} 取消全部遮盖；再按一次可重新选择区域，旧遮盖不会恢复。"),
    covers_how_6 => ("• Covers never take your keyboard, so keep typing in the app you're using.", "• 遮盖不会抢占键盘，你可以继续在当前应用中打字。"),
    covers_how_7 => ("• Covers show in screenshots and full-screen shares too. Sharing a single app window bypasses them, just like the full veil.", "• 遮盖也会出现在截图和全屏共享中；只共享单个应用窗口可绕过遮盖，与全屏遮罩相同。"),
    covers_select_title => ("Choose an area to cover", "选择要遮盖的区域"),
    covers_select_hint => ("Drag over the part of the screen you want to cover   ·   Click a window to cover it wherever it goes   ·   Esc to cancel", "拖动选择要遮盖的屏幕区域   ·   点击窗口可跟随遮盖   ·   按 Esc 取消"),

    // ----------------------------------------------------------------------- shortcuts
    shortcuts_title => ("Shortcuts", "快捷键"),
    shortcuts_subtitle => ("Work in any app, even while ScreenVeil is in the tray.", "在任何应用中都能用，即使 ScreenVeil 在托盘中。"),
    shortcuts_restore => ("Restore defaults", "恢复默认"),
    shortcuts_desc_toggle => ("Veils every display, and unveils when pressed again.", "遮罩所有显示器，再按一次取消遮罩。"),
    shortcuts_desc_panic => ("Shows your panic scene instantly, with no animation.", "立即显示紧急场景，无动画。"),
    shortcuts_desc_next => ("Switches to the next scene, even while veiled.", "切换到下一个场景，即使正在遮罩。"),
    shortcuts_desc_unveil => ("Optional. Only lifts the veil, never shows it.", "可选。只取消遮罩，从不显示遮罩。"),
    shortcuts_desc_covers => ("Covers a part of the screen you choose. Press again to remove every cover; this is the only way to remove them.", "遮盖你选择的部分屏幕。再按一次移除全部遮盖；这是移除遮盖的唯一方式。"),
    shortcuts_status_active => ("● Active", "● 已启用"),
    shortcuts_status_unavailable => ("● In use by another app", "● 被其他应用占用"),
    shortcuts_status_off => ("○ Off", "○ 未启用"),
    shortcuts_hint => ("Click a box and press a new combination. Esc cancels; Backspace clears an optional shortcut.", "点击框后按下新的组合键。Esc 取消；Backspace 清除可选快捷键。"),
    shortcuts_recorder_press => ("Press your shortcut…", "按下你的快捷键…"),
    shortcuts_recorder_tip => ("Click, then press the new keys", "点击后按下新按键"),
    shortcuts_record_failed => ("ScreenVeil couldn't listen to the keyboard. Please try again.", "ScreenVeil 无法监听键盘，请重试。"),
    shortcuts_toggle_empty => ("The veil shortcut can't be empty.", "遮罩快捷键不能为空。"),
    shortcuts_covers_empty => ("The cover shortcut can't be empty: it's the only way to remove a cover.", "遮盖快捷键不能为空：它是移除遮盖的唯一方式。"),
    shortcuts_already_used => ("Already used for “{name}”.", "已被“{name}”使用。"),

    // ------------------------------------------------------------------------ auto-veil
    auto_title => ("Auto-Veil", "自动遮罩"),
    auto_subtitle => ("Let ScreenVeil close the curtain for you. Every automatic veil shows a notification and is listed in Activity.", "让 ScreenVeil 自动拉上窗帘。每次自动遮罩都会发送通知并记录在活动中。"),
    auto_lock_title => ("Veil when Windows locks", "锁定时遮罩"),
    auto_lock_desc => ("When you come back and sign in, your screen stays veiled until you lift it.", "返回并登录后，屏幕会保持遮罩，直到你取消。"),
    auto_idle_title => ("Veil when I step away", "离开时遮罩"),
    auto_idle_desc => ("Veils your screen after a period without mouse or keyboard activity.", "一段时间没有鼠标或键盘操作后遮罩屏幕。"),
    auto_after => ("After", "之后"),
    auto_video_title => ("Not while I'm watching a video", "看视频时不遮罩"),
    auto_video_desc => ("Waits while a video or a full-screen app keeps your screen on (YouTube, Netflix, VLC, presentations), and starts counting once it stops. Turn this off if an app always keeps your screen on and Auto-Veil never starts.", "视频或全屏应用保持屏幕常亮时不计时，停止后开始计时。如果某个应用总是保持屏幕常亮导致自动遮罩无法触发，请关闭此项。"),
    auto_startup_title => ("Start a privacy session when Windows starts", "Windows 启动时开始隐私会话"),
    auto_startup_desc => ("If ScreenVeil starts with Windows, your screen begins veiled. (Turn on “Start with Windows” in General.)", "如果 ScreenVeil 随 Windows 启动，屏幕会在启动时处于遮罩状态。（请在“通用”中开启“随 Windows 启动”。）"),
    auto_while_veiled => ("While veiled", "遮罩期间"),
    auto_all_displays_title => ("Cover all displays", "遮盖所有显示器"),
    auto_all_displays_desc => ("Turn off to veil only your main display.", "关闭后只遮盖主显示器。"),
    auto_unveil_hint_title => ("Show a gentle unveil reminder", "显示取消遮罩提示"),
    auto_unveil_hint_desc => ("A small hint with your shortcut fades away after a few seconds.", "显示一个小提示和快捷键，几秒后淡出。"),
    auto_double_click_title => ("Double-click to unveil", "双击取消遮罩"),
    auto_double_click_desc => ("Convenient, but anyone at your computer could do it too.", "方便，但任何人碰到你的电脑也能这样做。"),
    auto_hide_cursor_title => ("Hide the mouse pointer", "隐藏鼠标指针"),
    auto_hide_cursor_desc => ("Makes disguise scenes look even more natural.", "让伪装场景看起来更自然。"),
    auto_panic_section => ("Panic button", "紧急按钮"),
    auto_panic_scene => ("Panic scene", "紧急场景"),
    auto_panic_desc => ("Shown instantly — without any animation — when you press the panic shortcut.", "按下紧急快捷键时立即显示——没有动画。"),

    // ----------------------------------------------------------------------- protection
    protection_title => ("Protection", "保护"),
    protection_subtitle => ("What ScreenVeil can protect — and, honestly, what it can't.", "ScreenVeil 能保护什么——以及（坦率地说）不能保护什么。"),
    protection_people_title => ("👥  People around you", "👥  身边的人"),
    protection_people_desc => ("The veil covers your displays, so anyone glancing at your screen in a library, café or shared room sees your scene instead of your content. Your apps keep running underneath.", "遮罩会盖住显示器，图书馆、咖啡馆或共享房间里的人只会看到你的场景而不是屏幕内容。应用在后台继续运行。"),
    protection_people_always => ("● Always active while veiled", "● 遮罩期间始终有效"),
    protection_shots_title => ("📷  Screenshots & screen sharing", "📷  截图与屏幕共享"),
    protection_shots_desc => ("While veiled, a screenshot or a share of your whole display shows the veil. Separately, ScreenVeil can hide its own window from supported capture tools.", "遮罩期间，整屏截图或共享会显示遮罩。此外，ScreenVeil 还可以在受支持的截图工具中隐藏自己的窗口。"),
    protection_hide_windows => ("Hide ScreenVeil's windows from screen capture", "从屏幕截图中隐藏 ScreenVeil 的窗口"),
    protection_badge_supported => ("● Supported on this PC", "● 此电脑支持"),
    protection_badge_partial => ("● Partially supported (older Windows)", "● 部分支持（较旧版 Windows）"),
    protection_badge_unavailable => ("● Not available on this PC", "● 此电脑不支持"),
    protection_detail_supported => ("Your dashboard won't appear in screenshots, recordings or screen shares made with supported tools (Snipping Tool, Print Screen, most meeting apps).", "使用受支持的工具（截图工具、Print Screen、大多数会议应用）进行截图、录屏或共享屏幕时，仪表盘不会出现。"),
    protection_detail_partial => ("On this version of Windows, ScreenVeil's window appears as a black box in supported captures instead of disappearing.", "在此版本的 Windows 上，ScreenVeil 的窗口在受支持的截图中会显示为黑块而不是消失。"),
    protection_detail_unavailable => ("This version of Windows doesn't offer capture exclusion. The veil itself still works normally.", "此版本的 Windows 不支持截图排除。遮罩本身仍可正常工作。"),
    protection_test_title => ("Test capture protection on this PC", "在本机测试截图保护"),
    protection_test_desc => ("Shows a pink test card for a moment, captures it the way screenshot tools do, then captures it again with protection on.", "短暂显示一张粉色测试卡，以截图工具的方式截取一次，然后开启保护后再截取一次。"),
    protection_testing => ("Testing…", "测试中…"),
    protection_run_test => ("Run capture test", "运行截图测试"),
    protection_protected_title => ("✓ Capture protection works on this PC", "✓ 截图保护在此电脑上有效"),
    protection_protected_desc => ("The test card was visible to a normal capture ({before} %) and hidden once protected ({after} % visible).", "测试卡在普通截图中可见（{before} %），开启保护后已隐藏（可见 {after} %）。"),
    protection_not_protected_title => ("✗ Capture protection isn't effective here", "✗ 截图保护在此处无效"),
    protection_not_protected_desc => ("The protected test card was still captured. Your Windows version or a display driver may not support it. The veil itself still works.", "受保护的测试卡仍被截取到了。你的 Windows 版本或显卡驱动可能不支持。遮罩本身仍可正常工作。"),
    protection_inconclusive_title => ("? The test was inconclusive", "? 测试结果不确定"),
    protection_inconclusive_desc => ("Something covered the test card while it was being captured. Make sure nothing is on top of the dashboard and try again.", "截取测试卡时有东西挡住了它。请确保仪表盘上方没有其他窗口后重试。"),
    protection_without => ("Without protection", "未开启保护"),
    protection_with => ("With protection", "开启保护"),
    protection_limits_title => ("Limitations — please read", "限制——请阅读"),
    protection_limit_1 => ("It cannot stop cameras. Phones, webcams pointed at the screen, capture cards and external recorders see whatever the monitor shows.", "它无法阻止摄像头。手机、对准屏幕的摄像头、采集卡和外部录像设备能看到显示器显示的一切。"),
    protection_limit_2 => ("Sharing a single window bypasses the veil. Share your whole screen, or stop sharing, when you need privacy.", "只共享单个窗口可绕过遮罩。需要隐私时请共享整个屏幕或停止共享。"),
    protection_limit_3 => ("Capture exclusion only covers ScreenVeil's own window, and only for tools that respect Windows' display-affinity setting.", "截图排除仅覆盖 ScreenVeil 自己的窗口，且只对遵循 Windows 显示亲和性设置的工具有效。"),
    protection_limit_4 => ("Windows' own shell UI (Start, Search, notifications, Ctrl+Alt+Del) can appear above the veil when you open it yourself.", "Windows 自带的界面（开始菜单、搜索、通知、Ctrl+Alt+Del）在你自己打开时会显示在遮罩上方。"),
    protection_limit_5 => ("Apps running as administrator or exclusive-full-screen games may draw above a normal app's veil.", "以管理员身份运行的应用或独占全屏游戏可能绘制在普通应用遮罩上方。"),
    protection_limit_6 => ("It's a privacy curtain, not a lock. Use Win + L to truly lock your PC.", "这是隐私窗帘，不是锁。要真正锁定电脑请使用 Win + L。"),

    // ----------------------------------------------------------------------- appearance
    appearance_title => ("Appearance", "外观"),
    appearance_subtitle => ("Make ScreenVeil feel like yours.", "让 ScreenVeil 更有你的风格。"),
    appearance_theme => ("Theme", "主题"),
    appearance_accent => ("Accent color", "强调色"),
    appearance_animations_title => ("Animations & transitions", "动画与过渡"),
    appearance_animations_desc => ("Fades, curtains and twinkling stars. Turn off for the snappiest, calmest experience.", "淡入淡出、幕布和闪烁星光。关闭可获得最迅捷、最平静的体验。"),
    appearance_preview => ("Preview", "预览"),
    appearance_speed_title => ("Transition speed", "过渡速度"),
    appearance_speed_desc => ("How long the veil takes to appear. The panic veil is always instant.", "遮罩出现所需的时间。紧急遮罩始终立即显示。"),
    appearance_quick => ("Quick", "快捷"),
    appearance_graceful => ("Graceful", "优雅"),

    // ------------------------------------------------------------------------- activity
    activity_title => ("Activity", "活动"),
    activity_subtitle => ("Your recent privacy sessions. This list never leaves this PC.", "最近的隐私会话。此列表不会离开本机。"),
    activity_clear => ("Clear history", "清除历史"),
    activity_clear_title => ("Clear activity history?", "清除活动历史？"),
    activity_clear_message => ("All recorded sessions will be permanently removed from this PC.", "所有已记录的会话都将从此电脑永久删除。"),
    activity_clear_confirm => ("Clear", "清除"),
    activity_stat_veils => ("Veils today", "今日遮罩次数"),
    activity_stat_time => ("Time veiled today", "今日遮罩时长"),
    activity_stat_panics => ("Panic veils (7 days)", "紧急遮罩（7 天）"),
    activity_keep_title => ("Keep an activity history", "保留活动历史"),
    activity_keep_desc => ("Records when the veil was shown and lifted — never what was on your screen.", "记录遮罩显示和取消的时间——绝不记录屏幕内容。"),
    activity_empty => ("No sessions yet. Veil your screen and it will show up here.", "还没有会话。遮罩屏幕后会显示在这里。"),
    activity_active => ("Active", "进行中"),
    activity_now => ("now", "现在"),
    activity_older => ("…and {count} older sessions.", "…以及另外 {count} 条更早的会话。"),

    // -------------------------------------------------------------------------- general
    general_title => ("General", "通用"),
    general_subtitle => ("Startup, tray and your data.", "启动、托盘与你的数据。"),
    general_startup_title => ("Start with Windows", "随 Windows 启动"),
    general_startup_desc => ("ScreenVeil starts quietly in the tray when you sign in, so your shortcut is always ready.", "登录时 ScreenVeil 会在托盘中静默启动，快捷键随时可用。"),
    general_tray_title => ("Keep running in the tray when I close this window", "关闭窗口时保持在托盘运行"),
    general_tray_desc => ("Turn off to exit ScreenVeil completely when the dashboard is closed.", "关闭此选项后，关闭仪表盘将完全退出 ScreenVeil。"),
    general_pin_title => ("Ask for my Windows PIN or password to close ScreenVeil", "关闭 ScreenVeil 时需要我的 Windows PIN 或密码"),
    general_pin_desc => ("Nobody else can quit ScreenVeil from the tray. Uses Windows Hello (PIN, fingerprint or face), or your Windows password if Hello isn't set up.", "其他人在托盘中无法退出 ScreenVeil。使用 Windows Hello（PIN、指纹或人脸），未设置时使用 Windows 密码。"),
    general_notifications_title => ("Notifications", "通知"),
    general_notifications_desc => ("Small reminders, e.g. when Auto-Veil turns on.", "小提醒，例如自动遮罩开启时。"),
    general_language_title => ("Language", "语言"),
    general_language_desc => ("Choose the language of the app.", "选择应用界面的语言。"),
    general_data_title => ("Your data stays here", "你的数据留在这里"),
    general_data_desc => ("ScreenVeil works fully offline. No account, no tracking, no cloud. Your settings, scenes and history are saved only in this folder:", "ScreenVeil 完全离线运行。无账号、无跟踪、无云端。你的设置、场景和历史仅保存在此文件夹："),
    general_open_folder => ("Open folder", "打开文件夹"),
    general_replay_tour => ("Replay welcome tour", "重播欢迎引导"),
    general_reset => ("Reset settings", "重置设置"),
    general_reset_title => ("Reset all settings?", "重置所有设置？"),
    general_reset_message => ("Shortcuts, theme, Auto-Veil and other preferences go back to their defaults. Your scenes and activity history are kept.", "快捷键、主题、自动遮罩及其他偏好会恢复默认值。你的场景和活动历史会保留。"),
    general_reset_confirm => ("Reset", "重置"),
    general_version => ("Version {version} · Windows 10 & 11", "版本 {version} · Windows 10 & 11"),

    // ----------------------------------------------------------------------- onboarding
    onboarding_welcome => ("Welcome to ScreenVeil", "欢迎使用 ScreenVeil"),
    onboarding_intro => ("ScreenVeil is a little digital curtain. Whenever people are around — in a library, a café or a shared room — close it with one shortcut, and open it again just as fast. Your apps keep running underneath.", "ScreenVeil 是一块小小的数字窗帘。无论是在图书馆、咖啡馆还是共享房间，只要按一个快捷键就能拉上它，再按一次即可恢复。底下的应用照常运行。"),
    onboarding_step2_title => ("One shortcut, anywhere", "一组快捷键，随处可用"),
    onboarding_step2_desc => ("Press this combination in any app to veil every display. Press it again to come back. You can change it later in Shortcuts.", "在任何应用中按下这组按键即可遮罩所有显示器，再按一次即可恢复。之后可在“快捷键”中修改。"),
    onboarding_try => ("Try it now", "立即试试"),
    onboarding_then_press => ("Then press {gesture} to unveil.", "然后按 {gesture} 取消遮罩。"),
    onboarding_step3_title => ("Pick your privacy scene", "选择你的隐私场景"),
    onboarding_step3_desc => ("This is what people will see. Create your own with pictures, colors and messages anytime.", "这就是别人会看到的内容。之后可以随时用图片、颜色和文字创建自己的场景。"),
    onboarding_done_title => ("You're all set", "一切就绪"),
    onboarding_panic_desc => ("In a hurry? The panic shortcut veils instantly, without any animation:", "赶时间？紧急快捷键会立即遮罩，没有任何动画："),
    onboarding_promise_title => ("Our privacy promise", "我们的隐私承诺"),
    onboarding_promise_desc => ("ScreenVeil works fully offline. No account, no tracking, no cloud. It never records your screen.", "ScreenVeil 完全离线运行。无账号、无跟踪、无云端。它绝不会录制你的屏幕。"),
    onboarding_startup_desc => ("Your shortcut is always ready.", "快捷键随时可用。"),
    onboarding_tray_desc => ("Closing the window won't stop ScreenVeil.", "关闭窗口不会停止 ScreenVeil。"),
    onboarding_back => ("Back", "返回"),
    onboarding_next => ("Next", "下一步"),
    onboarding_finish => ("Start using ScreenVeil", "开始使用 ScreenVeil"),

    // --------------------------------------------------------------------------- editor
    editor_title => ("Edit “{name}”", "编辑“{name}”"),
    editor_back => ("← Back", "← 返回"),
    editor_name => ("Name", "名称"),
    editor_look => ("Look", "外观"),
    editor_desktop_desc => ("Shows your laptop's own wallpaper with a calm, empty taskbar — it looks like an empty desktop.", "显示笔记本自带壁纸和安静的空任务栏——看起来就像空桌面。"),
    editor_blur_strength => ("Blur strength", "模糊强度"),
    editor_blur_desc => ("Text becomes unreadable even at “Slight”. ScreenVeil takes one snapshot when you veil, keeps it only in memory and discards it when you unveil.", "即使是“轻微”，文字也会变得不可读。ScreenVeil 在遮罩时截取一次画面，仅保存在内存中，取消遮罩时丢弃。"),
    editor_tint_color => ("Tint color", "色调颜色"),
    editor_tint_strength => ("Tint strength", "色调强度"),
    editor_message_section => ("Message", "文字"),
    editor_message_label => ("Message", "文字"),
    editor_message_hint => ("e.g. Be right back.", "例如：马上回来。"),
    editor_second_line => ("Second line", "第二行"),
    editor_optional => ("Optional", "可选"),
    editor_text_color => ("Text color", "文字颜色"),
    editor_show_clock => ("Show the time and date", "显示时间和日期"),
    editor_transition => ("Transition", "过渡效果"),
    editor_transition_desc => ("How the veil appears. The panic veil is always instant.", "遮罩出现的方式。紧急遮罩始终立即出现。"),
    editor_preview => ("Preview full screen", "全屏预览"),
    editor_live_preview => ("Live preview — exactly what appears on screen.", "实时预览——与屏幕上的最终效果完全一致。"),
    editor_save => ("Save scene", "保存场景"),

    // -------------------------------------------------------------- notifications/tray
    tray_veiled => ("ScreenVeil · Veiled ({scene})", "ScreenVeil · 已遮罩（{scene}）"),
    tray_visible => ("ScreenVeil · Screen visible", "ScreenVeil · 屏幕可见"),
    tray_unveil => ("Unveil screen", "取消遮罩"),
    tray_veil => ("Veil screen", "遮罩屏幕"),
    tray_panic => ("Panic veil", "紧急遮罩"),
    tray_cover_part => ("Cover part of the screen…", "遮盖屏幕的一部分…"),
    tray_cover_another => ("Cover another part…", "再遮盖一处…"),
    tray_uncover_with => ("Uncover everything with", "取消全部遮盖："),
    tray_scene => ("Scene", "场景"),
    tray_open => ("Open ScreenVeil", "打开 ScreenVeil"),
    tray_exit => ("Exit", "退出"),
    notify_shortcuts_title => ("Some shortcuts are unavailable", "部分快捷键不可用"),
    notify_shortcuts_message => ("Another app is using one of your ScreenVeil shortcuts. Open Shortcuts to pick a different one.", "其他应用正在占用 ScreenVeil 的某个快捷键。请打开“快捷键”换一个组合。"),
    notify_cover_failed_title => ("Couldn't start choosing an area", "无法开始选择区域"),
    notify_cover_failed_message => ("Something went wrong. Please try again.", "出了点问题，请重试。"),
    notify_displays_title => ("Your displays changed", "显示器发生变化"),
    notify_displays_message => ("Your cover might not hide the right part any more, so the whole screen is veiled. Unveil, then press {shortcut} to cover an area again.", "遮盖可能无法继续遮住正确的位置，因此已改为全屏遮罩。请取消遮罩，然后按 {shortcut} 重新选择区域。"),
    notify_window_closed_title => ("The covered window was closed", "被遮盖的窗口已关闭"),
    notify_window_closed_message => ("Its cover is gone too. If you open it again, cover it again.", "对应的遮盖也已移除。如果再次打开它，请重新遮盖。"),
    notify_veil_failed_title => ("ScreenVeil couldn't veil your screen", "ScreenVeil 无法遮罩屏幕"),
    notify_veil_failed_message => ("Something went wrong. Please try again.", "出了点问题，请重试。"),
    notify_auto_reason_idle => ("You were away for {mins} min.", "你离开了 {mins} 分钟。"),
    notify_auto_reason_lock => ("Windows was locked.", "Windows 已锁定。"),
    notify_auto_reason_startup => ("ScreenVeil started with Windows.", "ScreenVeil 随 Windows 启动。"),
    notify_auto_title => ("Auto-Veil is on", "自动遮罩已开启"),
    notify_auto_message => ("{reason} Your screen is veiled — use your shortcut to unveil.", "{reason} 屏幕已遮罩——使用快捷键取消遮罩。"),
    overlay_hint_double_click => ("Double-click anywhere to unveil", "双击任意位置取消遮罩"),
    overlay_hint_press => ("Press {gesture} to unveil", "按 {gesture} 取消遮罩"),
    notify_tray_title => ("ScreenVeil is still here", "ScreenVeil 仍在运行"),
    notify_tray_press => ("Press {gesture} any time to veil your screen.", "随时按 {gesture} 遮罩屏幕。"),
    notify_tray_use_icon => ("Use the tray icon to veil your screen.", "使用托盘图标遮罩屏幕。"),
    notify_tray_message => ("It's waiting quietly in the notification area. {shortcut}", "它正在通知区域安静地待命。{shortcut}"),
    auth_exit_message => ("Confirm it's you to close ScreenVeil.", "确认是本人后关闭 ScreenVeil。"),
    auth_turn_off_message => ("Confirm it's you to let anyone close ScreenVeil.", "确认是本人后允许任何人关闭 ScreenVeil。"),
    window_welcome_title => ("Welcome to ScreenVeil", "欢迎使用 ScreenVeil"),
    notify_window_failed_title => ("ScreenVeil's window couldn't open", "ScreenVeil 的窗口无法打开"),
    notify_window_failed_message => ("Your shortcuts and the tray menu still work.", "你的快捷键和托盘菜单仍可正常使用。"),
}

/// Replaces `{name}` placeholders in a translated template.
pub fn fill(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// Text with placeholders filled in.
pub fn trf(lang: Language, key: Key, args: &[(&str, &str)]) -> String {
    fill(tr(lang, key), args)
}

/// A count with singular and plural forms.
pub fn plural(lang: Language, count: usize, one: Key, many: Key) -> String {
    if count == 1 {
        tr(lang, one).to_string()
    } else {
        trf(lang, many, &[("count", &count.to_string())])
    }
}

/// The translated name of a built-in scene, or the scene's own name for user scenes.
pub fn scene_name(scene: &crate::models::PrivacyScene, lang: Language) -> String {
    use crate::scenes::defaults;
    if scene.is_built_in && scene.id == defaults::FROSTED_GLASS_ID {
        tr(lang, Key::builtin_frosted_glass).to_string()
    } else if scene.is_built_in && scene.id == defaults::DESKTOP_DISGUISE_ID {
        tr(lang, Key::builtin_laptop_wallpaper).to_string()
    } else {
        scene.name.clone()
    }
}

/// The translated name of a scene recorded in the activity history.
pub fn activity_scene_name(stored: &str, lang: Language) -> String {
    if stored == "Frosted Glass" {
        tr(lang, Key::builtin_frosted_glass).to_string()
    } else if stored == "Laptop Wallpaper" {
        tr(lang, Key::builtin_laptop_wallpaper).to_string()
    } else {
        stored.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_is_present_in_every_language() {
        for &key in ALL {
            for lang in Language::ALL {
                assert!(!tr(lang, key).trim().is_empty(), "{key:?} missing in {lang:?}");
            }
        }
    }

    #[test]
    fn placeholders_are_kept_in_translations() {
        for &key in ALL {
            let en: Vec<_> = tr(Language::English, key).match_indices('{').map(|(i, _)| i).collect();
            let zh: Vec<_> = tr(Language::Chinese, key).match_indices('{').map(|(i, _)| i).collect();
            assert_eq!(en.len(), zh.len(), "{key:?} has a different number of placeholders");
        }
    }

    #[test]
    fn fill_replaces_named_placeholders() {
        assert_eq!(fill("{a} and {b} and {a}", &[("a", "1"), ("b", "2")]), "1 and 2 and 1");
    }

    #[test]
    fn language_preference_resolves() {
        assert_eq!(UiLanguage::System.resolve(Language::Chinese), Language::Chinese);
        assert_eq!(UiLanguage::English.resolve(Language::Chinese), Language::English);
        assert_eq!(UiLanguage::Chinese.resolve(Language::English), Language::Chinese);
    }
}
