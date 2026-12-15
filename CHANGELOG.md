# Changelog

All notable changes to ScreenVeil are documented here. Versions follow [Semantic Versioning](https://semver.org/).

## [0.3.0] - 2026-12-15

Covers grow up: cover several parts at once, or a window wherever it goes. ScreenVeil is also open source now. Thanks to Yacine (Yasine8710) for the cover features and the display-change fix.

### Added
- **Cover several parts of the screen at once.** Once something is covered, use **+ Cover another** (Home or Cover areas) or **Cover another part…** in the tray menu. **Ctrl + Alt + B** still removes every cover at once, and is still the only way to remove them.
- **Covers that follow a window.** After pressing **Ctrl + Alt + B**, click a window instead of dragging. Its cover moves and resizes with it, hides while it's minimized, and goes away (with a notification) when the window is closed. The cover sits just above that window, so any window you bring in front stays visible, and it stays on even when the taskbar peeks at the covered window. It covers that one window (not the app's menus or pop-ups), follows a split second behind a fast drag, and is always a blur.

### Fixed
- **A cover could stop hiding its content when the displays changed.** Changing the resolution or scaling, or plugging in a monitor, moves your windows but not the cover. ScreenVeil now veils every display, removes the cover and tells you why; cover the area again once you unveil.
- **Choosing an area closed by itself** when started from the dashboard or the tray menu, because the dashboard minimizing itself looked like switching apps.

### Changed
- **ScreenVeil is open source** under GPL-3.0-or-later. The name and logo aren't part of the licence.

## [0.2.2] - 2026-11-27

### Added
- **Auto-Veil waits while you watch a video.** Watching YouTube, Netflix or a film in VLC isn't stepping away: while a video (or a full-screen app or presentation) keeps your screen on, Auto-Veil doesn't count that time and only starts counting once it stops. On by default; **Auto-Veil → Not while I'm watching a video** turns it off.

## [0.2.0] - unreleased

A native rewrite in Rust, two focused looks, and cover areas.

### Added
- **Two neutral themes: Black and White.** Near-black or pure white, with no pastel tint, plain grey shadows and a matching accent (electric blue for Black, graphite for White) that's picked automatically and can still be changed.
- **Cover areas.** Press **Ctrl + Alt + B** and drag out any rectangle on any monitor to keep that part of the screen covered (a blur of what was underneath, or the matching part of your wallpaper) while you keep using the rest. Covers never take keyboard focus and are locked: they can't be moved, resized or clicked away. Only **Ctrl + Alt + B** removes a cover, and the next press chooses a new area; covers are never remembered. `ScreenVeil.exe --cover` does the same as the shortcut.
- **Closing needs your PIN or password.** Exit (tray menu, or closing the window with tray mode off) first asks for your Windows Hello PIN, fingerprint or face, or your Windows password, so nobody else can quit ScreenVeil. On by default; turning it off asks too. `ScreenVeil.exe --exit` works like Exit.

### Fixed
- **Shortcuts couldn't be changed, or didn't work after changing.** The recorder's keyboard hook received no keys on some PCs, so recording now reads the pressed key straight from Windows' keyboard state: the recorded key code is exactly what Windows matches shortcuts against, on any layout (AltGr combinations on AZERTY, the number pad). The shortcut boxes also have a visible border so they look clickable.
- **Task View (Win+Tab) and Alt+Tab showed what was behind the veil.** Windows draws its switchers above every app, with live previews of your windows. While veiled, ScreenVeil now blocks Win+Tab, Alt+Tab, Alt+Esc, Ctrl+Esc, the Windows key and its combinations (Win+L still locks), and if Task View opens some other way, such as a touchpad swipe, it is closed at once and the veil comes back on top, within a fraction of a second and for as long as a touchpad swipe lasts. The same protection applies while a cover is showing (Win+Tab, Alt+Tab and Win+T only, so Start and the rest still work). ScreenVeil's own shortcuts keep working. The guard runs on its own thread, so a busy window never slows it down. While the veil or a cover is up, Windows animations are switched off, so a Task View opened by a touchpad swipe disappears in about 30 ms instead of 400 ms; they're restored afterwards (and at the next start if ScreenVeil was ended mid-way).
- Scene cards on the Privacy scenes page squeezed their text into a narrow column.
- Sliders had an invisible track, and the Shortcuts page showed keys in reverse order ("H + Alt + Ctrl").
- A few button icons showed as empty boxes.

### Changed
- **Rewritten in Rust**: one native 7 MB executable and a 4 MB installer, with no runtime to install. Your settings, scenes and history carry over.
- **Two looks only:** Frosted Glass (blur) and Laptop Wallpaper. The decorative scenes (Cloudy Day, Midnight, Study Mode, Do Not Disturb, Workspace) and custom pictures are gone; old ones are removed automatically on first start. You can still make your own blur or wallpaper variations.
- The panic veil now defaults to Laptop Wallpaper, which appears the fastest.

- A stray line in the installer script that broke installer builds.

### Known
- Not code-signed yet, so Windows Smart App Control may block it (see README).

## [0.1.0-beta.2] - 2026-11-12

A smoothness update: the dashboard and the veil now run at a steady frame rate.

### Fixed
- **Laggy dashboard.** The background glows were live 140 px blurs that Windows recomputed whenever anything changed. They're now soft gradients that look the same and cost almost nothing.
- **Stuttering scrolling and hovering.** Cards, their shadows and scene previews are now drawn once and reused, instead of being redrawn on every frame. In testing, dashboard frame rates went from about 33 fps (dipping to 13) to about 64–78 fps.
- **First visit to a page hitched.** Pages are now prepared quietly in the background after the dashboard opens.
- **Veil transitions** (Fade, Curtain, Bloom) reuse pre-rendered layers, and the on-screen clock redraws only when the minute changes.
- Scene cards fit three per row at the default window size.

## [0.1.0-beta.1] - 2026-11-12

The first test release, covering the full MVP.

### Added
- **Instant privacy veil** on every display, with a global shortcut (default **Ctrl + Alt + H**) and a big button in the dashboard.
- **Panic veil** (default **Ctrl + Alt + P**): appears instantly, without animation, using its own scene.
- **Privacy scenes**: Cloudy Day, Midnight, Study Mode, Do Not Disturb, Frosted Glass (blur), Workspace (document disguise) and Empty Desktop (your wallpaper). Create, edit, duplicate and delete your own scenes with pictures, solid colors, gradients, decorations, messages, a clock and transitions.
- **Blur mode** with Slight, Medium, Strong and Complete strength, built from an in-memory snapshot that is never saved.
- **Disguise mode**: custom pictures, a fake empty desktop, a productivity-style document screen and custom messages.
- **Next scene** shortcut (default **Ctrl + Alt + N**) and an optional separate **unveil-only** shortcut.
- **Auto-Veil**: optional veiling when Windows locks, after inactivity, or when ScreenVeil starts with Windows. Every automatic veil shows a notification and is logged.
- **Protection page**: an honest explanation of what can and cannot be protected, an option to hide ScreenVeil's own windows from supported screen capture (`SetWindowDisplayAffinity`), and a built-in capture self-test.
- **System tray** icon with a menu for veil, panic, scene switching, dashboard and exit.
- **Activity** history of privacy sessions, stored only on this PC.
- **Appearance**: Blush, Lavender, Cream and Midnight themes, accent colors, and adjustable animations.
- **First-run welcome tour**, optional start with Windows, and multi-monitor and per-monitor DPI support.
- A per-user Windows installer (no administrator rights needed), a portable zip, and CI that builds, tests and smoke-tests the installer.
