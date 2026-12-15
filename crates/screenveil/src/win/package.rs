//! Awareness of running as a Microsoft Store (MSIX) package.
//!
//! A packaged app can't use the registry "Run" key to start with Windows (its registry writes are
//! private to the package), so it uses the startup task declared in AppxManifest.xml instead.

use std::sync::OnceLock;

use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;

/// The startup task id from packaging/msix/AppxManifest.template.xml.
const STARTUP_TASK_ID: &str = "ScreenVeilStartup";
const APPMODEL_ERROR_NO_PACKAGE: u32 = 15700;

/// True when ScreenVeil runs as an installed Store (MSIX) package.
pub fn is_packaged() -> bool {
    static PACKAGED: OnceLock<bool> = OnceLock::new();
    *PACKAGED.get_or_init(|| {
        let mut length = 0u32;
        let result = unsafe { GetCurrentPackageFullName(&mut length, std::ptr::null_mut()) };
        result != APPMODEL_ERROR_NO_PACKAGE
    })
}

/// True when Windows started the packaged app at sign-in through its startup task.
pub fn launched_at_startup() -> bool {
    if !is_packaged() {
        return false;
    }
    use windows::ApplicationModel::Activation::ActivationKind;
    use windows::ApplicationModel::AppInstance;
    AppInstance::GetActivatedEventArgs().and_then(|args| args.Kind()).map(|kind| kind == ActivationKind::StartupTask).unwrap_or(false)
}

/// Turns the packaged app's startup task on or off. Runs in the background because Windows may
/// take a moment (and the user can override it in Task Manager → Startup apps).
pub fn set_startup_task(enabled: bool) {
    std::thread::spawn(move || {
        use windows::ApplicationModel::{StartupTask, StartupTaskState};
        let result = (|| -> windows::core::Result<StartupTaskState> {
            let task = StartupTask::GetAsync(&windows::core::HSTRING::from(STARTUP_TASK_ID))?.get()?;
            if enabled {
                task.RequestEnableAsync()?.get()
            } else {
                task.Disable()?;
                task.State()
            }
        })();
        match result {
            Ok(state) if enabled && state != StartupTaskState::Enabled && state != StartupTaskState::EnabledByPolicy => {
                crate::log::info(&format!("Start with Windows is turned off in Windows settings (startup task state {}).", state.0));
            }
            Ok(_) => {}
            Err(e) => crate::log::error("Updating the startup task failed", &e.to_string()),
        }
    });
}
