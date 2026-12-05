//! Automatic startup with the user's session.
//!
//! On Windows it's registered under
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`: per-user, no
//! administrator permissions needed, and visible in Task Manager, so it can be
//! disabled from there even if the application disappears.
//!
//! On Linux it's an XDG autostart entry, `~/.config/autostart/<name>.desktop`:
//! per-user too, honoured by every mainstream desktop, and removable by
//! deleting that file even if the application disappears.
//!
//! Always disabled by default: adding something to system startup is the
//! user's decision, not the program's.

use anyhow::{Context, Result};
use auto_launch::AutoLaunchBuilder;
use tracing::info;

/// Name of the entry, as it appears in the system.
const APP_NAME: &str = "Factorio Discord Rich Presence";

/// The path as the autostart entry must spell it.
///
/// A `.desktop` file's `Exec` key is split on spaces unless quoted, and the
/// library writes the path verbatim, so a path with spaces has to arrive
/// already quoted. The registry value on Windows is used as is.
fn app_path(exe: &str) -> String {
    if cfg!(unix) && exe.contains(' ') {
        format!("\"{exe}\"")
    } else {
        exe.to_string()
    }
}

fn launcher() -> Result<auto_launch::AutoLaunch> {
    let exe = crate::paths::current_exe()?;
    let exe = app_path(&exe.to_string_lossy());

    AutoLaunchBuilder::new()
        .set_app_name(APP_NAME)
        .set_app_path(&exe)
        // Without this, starting from the registry would open in console mode.
        .set_args(&["--tray"])
        .build()
        .context("could not prepare the autostart entry")
}

pub fn is_enabled() -> bool {
    launcher()
        .and_then(|l| l.is_enabled().context("autostart query"))
        .unwrap_or(false)
}

pub fn set_enabled(enabled: bool) -> Result<()> {
    let launcher = launcher()?;
    if enabled {
        launcher.enable().context("could not enable autostart")?;
        info!("autostart enabled");
    } else {
        launcher.disable().context("could not disable autostart")?;
        info!("autostart disabled");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn a_path_with_spaces_is_quoted_for_the_desktop_entry() {
        assert_eq!(app_path("/opt/my apps/drp"), "\"/opt/my apps/drp\"");
        assert_eq!(app_path("/opt/apps/drp"), "/opt/apps/drp");
    }

    #[test]
    #[cfg(windows)]
    fn a_windows_path_is_left_as_it_is() {
        assert_eq!(app_path(r"C:\My Apps\drp.exe"), r"C:\My Apps\drp.exe");
    }
}
