//! Confirms that the PC's owner is present before ScreenVeil can be closed, so nobody else can
//! quit it from the tray menu.
//!
//! Windows Hello comes first (the same PIN, fingerprint or face used to sign in to Windows). On PCs
//! without Windows Hello, Windows' own credential dialog asks for the account password, which is
//! checked with `LogonUserW` and must belong to the signed-in user. The password only passes
//! through memory for the check and is wiped right after.
//!
//! The prompt runs on a background thread so the tray, shortcuts and veil keep working; the
//! answer is posted back to the controller window as `WM_APP_AUTH_RESULT`.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED, HANDLE};
use windows_sys::Win32::Security::Credentials::{
    CredUIPromptForWindowsCredentialsW, CredUnPackAuthenticationBufferW, CREDUIWIN_ENUMERATE_CURRENT_USER, CREDUI_INFOW, CRED_PACK_PROTECTED_CREDENTIALS,
};
use windows_sys::Win32::Security::{EqualSid, GetTokenInformation, LogonUserW, TokenUser, LOGON32_LOGON_INTERACTIVE, LOGON32_PROVIDER_DEFAULT, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::WindowsAndMessaging::WM_APP;

use super::{post, wide, Hwnd};

/// Posted to the target window: wParam = 1 if verified, lParam = the purpose given to `request`.
pub const WM_APP_AUTH_RESULT: u32 = WM_APP + 22;

const ERROR_LOGON_FAILURE: u32 = 1326;
const MAX_PASSWORD_TRIES: usize = 3;

static PENDING: AtomicBool = AtomicBool::new(false);

/// Asks the user to confirm it's them. `owner` is the window the prompt belongs to; the answer
/// goes to `target`. Does nothing if a prompt is already open.
pub fn request(owner: Hwnd, target: Hwnd, purpose: isize, message: &str) {
    if PENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    let message = message.to_string();
    std::thread::spawn(move || {
        let verified = verify(owner, &message);
        crate::log::info(if verified { "Identity confirmed." } else { "Identity not confirmed; ScreenVeil stays open." });
        PENDING.store(false, Ordering::SeqCst);
        post(target, WM_APP_AUTH_RESULT, verified as usize, purpose);
    });
}

fn verify(owner: Hwnd, message: &str) -> bool {
    match windows_hello(owner, message) {
        // Windows Hello answered (verified, cancelled or failed): that's final.
        Some(verified) => verified,
        // No Windows Hello on this PC (or it couldn't start): ask for the password instead.
        None => password(owner, message),
    }
}

/// Windows Hello: PIN, fingerprint or face. `None` if it isn't available.
fn windows_hello(owner: Hwnd, message: &str) -> Option<bool> {
    use windows::core::HSTRING;
    use windows::Foundation::IAsyncOperation;
    use windows::Security::Credentials::UI::{UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::WinRT::IUserConsentVerifierInterop;

    let availability = UserConsentVerifier::CheckAvailabilityAsync().ok()?.get().ok()?;
    if availability != UserConsentVerifierAvailability::Available {
        crate::log::info(&format!("Windows Hello isn't available ({}); asking for the password.", availability.0));
        return None;
    }
    let interop = windows::core::factory::<UserConsentVerifier, IUserConsentVerifierInterop>().ok()?;
    let operation: IAsyncOperation<UserConsentVerificationResult> =
        match unsafe { interop.RequestVerificationForWindowAsync(HWND(owner as *mut c_void), &HSTRING::from(message)) } {
            Ok(op) => op,
            Err(e) => {
                crate::log::error("Windows Hello couldn't start", &e.to_string());
                return None;
            }
        };
    match operation.get() {
        Ok(result) => Some(result == UserConsentVerificationResult::Verified),
        Err(e) => {
            crate::log::error("Windows Hello failed", &e.to_string());
            None
        }
    }
}

/// Windows' credential dialog for the signed-in account, checked with `LogonUserW`.
fn password(owner: Hwnd, message: &str) -> bool {
    let caption = wide("ScreenVeil");
    let text = wide(message);
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        hwndParent: owner as _,
        pszMessageText: text.as_ptr(),
        pszCaptionText: caption.as_ptr(),
        hbmBanner: null_mut(),
    };
    let mut last_error = 0u32;
    for _ in 0..MAX_PASSWORD_TRIES {
        let mut package = 0u32;
        let mut buffer: *mut c_void = null_mut();
        let mut size = 0u32;
        let mut save = 0;
        let result = unsafe {
            CredUIPromptForWindowsCredentialsW(&info, last_error, &mut package, null(), 0, &mut buffer, &mut size, &mut save, CREDUIWIN_ENUMERATE_CURRENT_USER)
        };
        if result == ERROR_CANCELLED {
            return false;
        }
        if result != 0 || buffer.is_null() {
            crate::log::error("The Windows password prompt failed", &format!("error {result}"));
            return false;
        }
        let verified = check_packed_credentials(buffer, size);
        unsafe {
            wipe(buffer.cast(), size as usize);
            CoTaskMemFree(buffer);
        }
        if verified {
            return true;
        }
        last_error = ERROR_LOGON_FAILURE;
    }
    false
}

/// Unpacks what the user typed and checks it belongs to the signed-in user.
fn check_packed_credentials(buffer: *mut c_void, size: u32) -> bool {
    let mut user = vec![0u16; 514];
    let mut domain = vec![0u16; 338];
    let mut secret = vec![0u16; 1024];
    let (mut user_len, mut domain_len, mut secret_len) = (user.len() as u32, domain.len() as u32, secret.len() as u32);
    let unpacked = unsafe {
        CredUnPackAuthenticationBufferW(
            CRED_PACK_PROTECTED_CREDENTIALS,
            buffer,
            size,
            user.as_mut_ptr(),
            &mut user_len,
            domain.as_mut_ptr(),
            &mut domain_len,
            secret.as_mut_ptr(),
            &mut secret_len,
        )
    };
    let verified = unpacked != 0 && {
        let user_name = super::from_wide(&user);
        let domain_name = super::from_wide(&domain);
        // "PC\name" or "MicrosoftAccount\name@example.com" arrive as one string.
        let (domain_name, user_name) = match (domain_name.is_empty(), user_name.split_once('\\')) {
            (true, Some((d, u))) => (d.to_string(), u.to_string()),
            _ => (domain_name, user_name),
        };
        logs_in_as_current_user(&user_name, &domain_name, &secret)
    };
    unsafe {
        wipe(secret.as_mut_ptr().cast(), secret.len() * 2);
    }
    if unpacked == 0 {
        crate::log::error("Reading the typed credentials failed", &format!("error {}", unsafe { GetLastError() }));
    }
    verified
}

fn logs_in_as_current_user(user: &str, domain: &str, secret: &[u16]) -> bool {
    let user_w = wide(user);
    let domain_w = wide(domain);
    let mut token: HANDLE = null_mut();
    let ok = unsafe {
        LogonUserW(
            user_w.as_ptr(),
            if domain.is_empty() { null() } else { domain_w.as_ptr() },
            secret.as_ptr(),
            LOGON32_LOGON_INTERACTIVE,
            LOGON32_PROVIDER_DEFAULT,
            &mut token,
        )
    };
    if ok == 0 {
        return false;
    }
    let same = unsafe {
        let mut own: HANDLE = null_mut();
        let same = OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut own) != 0 && same_user(token, own);
        if !own.is_null() {
            CloseHandle(own);
        }
        same
    };
    unsafe {
        CloseHandle(token);
    }
    same
}

/// True if both tokens belong to the same Windows account.
unsafe fn same_user(a: HANDLE, b: HANDLE) -> bool {
    let read = |token: HANDLE| -> Option<Vec<u8>> {
        let mut needed = 0u32;
        GetTokenInformation(token, TokenUser, null_mut(), 0, &mut needed);
        if needed == 0 {
            return None;
        }
        let mut data = vec![0u8; needed as usize];
        (GetTokenInformation(token, TokenUser, data.as_mut_ptr().cast(), needed, &mut needed) != 0).then_some(data)
    };
    match (read(a), read(b)) {
        (Some(x), Some(y)) => {
            let sid_x = (*(x.as_ptr() as *const TOKEN_USER)).User.Sid;
            let sid_y = (*(y.as_ptr() as *const TOKEN_USER)).User.Sid;
            EqualSid(sid_x, sid_y) != 0
        }
        _ => false,
    }
}

/// Overwrites memory that held a password, in a way the optimizer can't skip.
unsafe fn wipe(ptr: *mut u8, len: usize) {
    for i in 0..len {
        std::ptr::write_volatile(ptr.add(i), 0);
    }
}
