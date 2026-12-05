//! Linux: Steam is looked for in the places it's known to live, native and
//! Flatpak, instead of asking a registry that doesn't exist here.
//!
//! The paths are derived from `$HOME` and `$XDG_DATA_HOME` and the selection
//! logic takes them as arguments, so tests can point it at a fake tree.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use super::{active_account, Steam, FLATPAK_ID};

/// The process is called `steam` natively and inside the Flatpak sandbox
/// alike (`steamwebhelper` and the like are different names).
const STEAM_PROCESS: &str = "steam";

/// Locates Steam and the active account.
pub fn locate() -> Result<Steam> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("could not read $HOME to locate Steam")?;
    let xdg_data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    locate_in(&home, xdg_data.as_deref())
}

/// Every place a Steam root can be, most likely first, with whether it's the
/// Flatpak one.
fn candidates(home: &Path, xdg_data: Option<&Path>) -> Vec<(PathBuf, bool)> {
    let data_home = xdg_data
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join(".local").join("share"));

    vec![
        (data_home.join("Steam"), false),
        (home.join(".steam").join("steam"), false),
        (home.join(".steam").join("root"), false),
        (
            home.join(".var")
                .join("app")
                .join(FLATPAK_ID)
                .join(".local")
                .join("share")
                .join("Steam"),
            true,
        ),
    ]
}

/// `~/.steam/steam` is normally a symlink to `~/.local/share/Steam`: the same
/// installation must not be counted twice.
fn is_same(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn locate_in(home: &Path, xdg_data: Option<&Path>) -> Result<Steam> {
    let mut found: Vec<Steam> = Vec::new();
    let mut last_error = None;

    for (root, flatpak) in candidates(home, xdg_data) {
        // A Steam that has never had anybody log in has no `userdata`: nothing to configure.
        if !root.join("userdata").is_dir() || found.iter().any(|s| is_same(&s.root, &root)) {
            continue;
        }
        match active_account(&root, None) {
            Ok(account) => found.push(Steam {
                exe: exe_for(&root, flatpak),
                root,
                account,
                flatpak,
            }),
            Err(err) => last_error = Some(err),
        }
    }

    // With a native and a Flatpak Steam side by side, the one that has the game wins.
    let chosen = found
        .iter()
        .position(Steam::factorio_installed)
        .or(if found.is_empty() { None } else { Some(0) });
    match chosen {
        Some(index) => Ok(found.swap_remove(index)),
        None => match last_error {
            Some(err) => Err(err),
            None => bail!(
                "Steam not found: looked in ~/.local/share/Steam, ~/.steam/steam and the \
                 Flatpak data folder (~/.var/app/{FLATPAK_ID})"
            ),
        },
    }
}

/// What to run to talk to this Steam.
fn exe_for(root: &Path, flatpak: bool) -> PathBuf {
    if flatpak {
        return PathBuf::from("flatpak");
    }
    let script = root.join("steam.sh");
    if script.is_file() {
        script
    } else {
        PathBuf::from("steam")
    }
}

/// Is there a Steam process running?
pub fn is_running() -> bool {
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system
        .processes()
        .values()
        .any(|process| process.name().to_string_lossy() == STEAM_PROCESS)
}

/// The command with the arguments needed to run Steam with `extra` after them.
fn command(steam: &Steam, extra: Option<&str>) -> Command {
    let mut command = Command::new(&steam.exe);
    if steam.flatpak {
        command.args(["run", FLATPAK_ID]);
    }
    command.args(extra);
    // Steam outlives us and mustn't hold on to our terminal.
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

pub fn request_shutdown(steam: &Steam) -> Result<()> {
    command(steam, Some("-shutdown"))
        .spawn()
        .with_context(|| format!("could not run {}", steam.exe.display()))?;
    Ok(())
}

pub fn start(steam: &Steam) -> Result<()> {
    command(steam, None)
        .spawn()
        .with_context(|| format!("could not start {}", steam.exe.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("drp-steam-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A Steam tree with one remembered account; Factorio installed or not.
    fn make_steam(root: &Path, with_factorio: bool) {
        std::fs::create_dir_all(root.join("userdata/275875734/config")).unwrap();
        std::fs::create_dir_all(root.join("steamapps")).unwrap();
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::write(
            root.join("config/loginusers.vdf"),
            "\"users\"\n{\n\t\"76561198236141462\"\n\t{\n\t\t\"Timestamp\"\t\t\"1\"\n\t}\n}\n",
        )
        .unwrap();
        if with_factorio {
            std::fs::write(
                root.join("steamapps/appmanifest_427520.acf"),
                "\"AppState\"{}",
            )
            .unwrap();
        }
    }

    fn flatpak_root(home: &Path) -> PathBuf {
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam")
    }

    #[test]
    fn finds_the_native_steam() {
        let home = tempdir("native");
        make_steam(&home.join(".local/share/Steam"), true);

        let steam = locate_in(&home, None).unwrap();
        assert_eq!(steam.root, home.join(".local/share/Steam"));
        assert_eq!(steam.account, 275_875_734);
        assert!(!steam.flatpak);
        assert!(steam.factorio_installed());
    }

    #[test]
    fn finds_the_flatpak_steam() {
        let home = tempdir("flatpak");
        make_steam(&flatpak_root(&home), true);

        let steam = locate_in(&home, None).unwrap();
        assert_eq!(steam.root, flatpak_root(&home));
        assert!(steam.flatpak);
        assert_eq!(steam.exe, PathBuf::from("flatpak"));
    }

    #[test]
    fn honours_xdg_data_home() {
        let home = tempdir("xdg");
        let data = home.join("elsewhere");
        make_steam(&data.join("Steam"), true);

        let steam = locate_in(&home, Some(&data)).unwrap();
        assert_eq!(steam.root, data.join("Steam"));
    }

    #[test]
    fn prefers_the_steam_that_has_the_game() {
        let home = tempdir("both");
        make_steam(&home.join(".local/share/Steam"), false);
        make_steam(&flatpak_root(&home), true);

        let steam = locate_in(&home, None).unwrap();
        assert!(steam.flatpak, "the native Steam doesn't have Factorio");
    }

    #[test]
    fn without_the_game_anywhere_the_first_steam_is_used() {
        let home = tempdir("nogame");
        make_steam(&home.join(".local/share/Steam"), false);
        make_steam(&flatpak_root(&home), false);

        let steam = locate_in(&home, None).unwrap();
        assert!(!steam.flatpak);
    }

    #[test]
    fn the_steam_symlink_is_not_counted_twice() {
        let home = tempdir("symlink");
        make_steam(&home.join(".local/share/Steam"), true);
        std::fs::create_dir_all(home.join(".steam")).unwrap();
        std::os::unix::fs::symlink(
            home.join(".local/share/Steam"),
            home.join(".steam").join("steam"),
        )
        .unwrap();

        let steam = locate_in(&home, None).unwrap();
        assert_eq!(steam.root, home.join(".local/share/Steam"));
    }

    #[test]
    fn a_legacy_dot_steam_install_is_found() {
        let home = tempdir("legacy");
        make_steam(&home.join(".steam/steam"), true);

        let steam = locate_in(&home, None).unwrap();
        assert_eq!(steam.root, home.join(".steam/steam"));
    }

    #[test]
    fn no_steam_is_a_clear_error() {
        let home = tempdir("none");
        let err = locate_in(&home, None).unwrap_err().to_string();
        assert!(err.contains("Steam not found"), "{err}");
    }

    #[test]
    fn a_native_steam_uses_its_launch_script_when_present() {
        let root = tempdir("script");
        assert_eq!(exe_for(&root, false), PathBuf::from("steam"));
        std::fs::write(root.join("steam.sh"), "#!/bin/sh\n").unwrap();
        assert_eq!(exe_for(&root, false), root.join("steam.sh"));
    }

    #[test]
    fn flatpak_commands_go_through_flatpak_run() {
        let steam = Steam {
            root: PathBuf::from("root"),
            exe: PathBuf::from("flatpak"),
            account: 1,
            flatpak: true,
        };
        let shutdown = command(&steam, Some("-shutdown"));
        let args: Vec<_> = shutdown.get_args().collect();
        assert_eq!(args, ["run", FLATPAK_ID, "-shutdown"]);
    }
}
