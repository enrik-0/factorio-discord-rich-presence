//! Windows notifications ("toasts").
//!
//! The tray entry is easy to miss: the icon usually lives in the hidden
//! overflow area. A toast makes sure a new version is actually noticed.
//!
//! Windows only shows toasts for an application it knows: an AppUserModelID
//! registered per user under `HKCU\Software\Classes\AppUserModelId`, which
//! also gives the toast its name. No administrator rights needed; the
//! installer removes the key on uninstall.

use anyhow::{bail, Result};
use tauri_winrt_notification::Toast;
use tracing::{debug, info};

use crate::update::UpdateInfo;

/// Also set on the Start-menu shortcut by the installer: keep both in step.
pub const APP_USER_MODEL_ID: &str = "enrik0.FactorioDiscordRP";

const DISPLAY_NAME: &str = "Factorio Discord RP";

/// Action sent back when the toast's button is pressed.
const ACTION_DOWNLOAD: &str = "download";

/// Shows "update available". Clicking the toast or its button opens the
/// release page, as long as the app is still running (it is in tray mode).
pub fn update_available(update: &UpdateInfo) -> Result<()> {
    register_app_id()?;

    let url = update.url.clone();
    Toast::new(APP_USER_MODEL_ID)
        .title("Update available")
        .text1(&format!("Factorio Discord RP v{} is out.", update.version))
        .text2(&format!(
            "You have v{}. Click to download it.",
            env!("CARGO_PKG_VERSION")
        ))
        .add_button("Download", ACTION_DOWNLOAD)
        .on_activated(move |_action| {
            // Both the body and the button lead to the same place.
            crate::open_url(&url);
            Ok(())
        })
        .show()?;

    info!(version = %update.version, "update notification shown");
    Ok(())
}

/// Makes Windows know our AppUserModelID (idempotent).
fn register_app_id() -> Result<()> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};

    let subkey = wide(&format!(
        r"Software\Classes\AppUserModelId\{APP_USER_MODEL_ID}"
    ));
    let name = wide("DisplayName");
    let value = wide(DISPLAY_NAME);

    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        )
    };
    if status != ERROR_SUCCESS {
        bail!("could not register the notification identity (error {status})");
    }
    debug!("notification identity registered");
    Ok(())
}

/// NUL-terminated UTF-16, as Win32 wants it.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
