//! Windows notifications ("toasts").
//!
//! The tray entry is easy to miss: the icon usually lives in the hidden
//! overflow area. A toast makes sure a new version is actually noticed.
//!
//! Windows only shows toasts for an application it knows: an AppUserModelID
//! registered per user under `HKCU\Software\Classes\AppUserModelId`, which
//! also gives the toast its name. No administrator rights needed; the
//! installer removes the key on uninstall.

use anyhow::{bail, Context, Result};
use tracing::{debug, info};
use windows::core::HSTRING;
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

use crate::update::UpdateInfo;

/// Also set on the Start-menu shortcut by the installer: keep both in step.
pub const APP_USER_MODEL_ID: &str = "enrik0.FactorioDiscordRP";

const DISPLAY_NAME: &str = "Factorio Discord RP";

/// Shows "update available". Clicking the toast or its button opens the
/// release page.
///
/// Uses *protocol* activation: the URL travels inside the toast and Windows
/// opens it itself. A callback in this process would only work while the app
/// is alive and still holds the toast object, which isn't the case once the
/// toast sits in the notification center or the app has closed.
pub fn update_available(update: &UpdateInfo) -> Result<()> {
    register_app_id()?;

    let xml = toast_xml(update, env!("CARGO_PKG_VERSION"));
    let document = XmlDocument::new()?;
    document
        .LoadXml(&HSTRING::from(xml))
        .context("invalid toast XML")?;
    let toast = ToastNotification::CreateToastNotification(&document)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_USER_MODEL_ID))?
        .Show(&toast)?;

    info!(version = %update.version, "update notification shown");
    Ok(())
}

fn toast_xml(update: &UpdateInfo, current: &str) -> String {
    let url = escape(&update.url);
    format!(
        r#"<toast activationType="protocol" launch="{url}">
  <visual>
    <binding template="ToastGeneric">
      <text>Update available</text>
      <text>Factorio Discord RP v{latest} is out.</text>
      <text>You have v{current}. Click to download it.</text>
    </binding>
  </visual>
  <actions>
    <action content="Download" activationType="protocol" arguments="{url}"/>
  </actions>
</toast>"#,
        latest = escape(&update.version),
        current = escape(current),
    )
}

/// Minimal XML escaping for text and attribute values.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toast_opens_the_release_page_by_itself() {
        let xml = toast_xml(
            &UpdateInfo {
                version: "0.8.0".into(),
                url: "https://example.com/r?a=1&b=2".into(),
            },
            "0.7.0",
        );
        // Both the body and the button carry the (escaped) URL, so Windows
        // opens it with no help from the app.
        assert!(
            xml.contains(r#"activationType="protocol" launch="https://example.com/r?a=1&amp;b=2""#)
        );
        assert!(xml.contains(r#"arguments="https://example.com/r?a=1&amp;b=2""#));
        assert!(xml.contains("v0.8.0 is out"));
        assert!(xml.contains("You have v0.7.0"));
    }
}
