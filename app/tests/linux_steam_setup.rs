//! End-to-end: the real binary configuring Steam's launch options, against a
//! fake Steam tree under a fake `$HOME`, native and Flatpak.
//!
//! The files are laid out like Steam's own: `userdata/<account>/config/
//! localconfig.vdf`, `config/loginusers.vdf`, `steamapps/appmanifest_427520.acf`.
#![cfg(unix)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use common::{app_env, fake_executable, idle, process_exists, tempdir, BIN};

const ACCOUNT: u32 = 275_875_734;

const LOGINUSERS: &str =
    "\"users\"\n{\n\t\"76561198236141462\"\n\t{\n\t\t\"AccountName\"\t\t\"someone\"\n\t\t\"Timestamp\"\t\t\"1790450811\"\n\t}\n}\n";

fn localconfig(launch_options: Option<&str>) -> String {
    let options = launch_options
        .map(|value| format!("\t\t\t\t\t\t\"LaunchOptions\"\t\t\"{value}\"\n"))
        .unwrap_or_default();
    format!(
        "\"UserLocalConfigStore\"\n{{\n\t\"Software\"\n\t{{\n\t\t\"Valve\"\n\t\t{{\n\t\t\t\"Steam\"\n\t\t\t{{\n\t\t\t\t\"apps\"\n\t\t\t\t{{\n\t\t\t\t\t\"427520\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"playtime\"\t\t\"54904\"\n{options}\t\t\t\t\t}}\n\t\t\t\t}}\n\t\t\t}}\n\t\t}}\n\t}}\n\t\"friends\"\n\t{{\n\t\t\"427520\"\t\t\"1\"\n\t}}\n}}\n"
    )
}

/// A Steam tree at `root`; returns the path of its `localconfig.vdf`.
fn make_steam(root: &Path, with_factorio: bool, launch_options: Option<&str>) -> PathBuf {
    let config = root.join(format!("userdata/{ACCOUNT}/config"));
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(root.join("config")).unwrap();
    std::fs::create_dir_all(root.join("steamapps")).unwrap();
    std::fs::write(root.join("config/loginusers.vdf"), LOGINUSERS).unwrap();
    if with_factorio {
        std::fs::write(
            root.join("steamapps/appmanifest_427520.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"427520\"\n}\n",
        )
        .unwrap();
    }
    let path = config.join("localconfig.vdf");
    std::fs::write(&path, localconfig(launch_options)).unwrap();
    path
}

fn native(root: &Path) -> PathBuf {
    root.join("home/.local/share/Steam")
}

fn flatpak(root: &Path) -> PathBuf {
    root.join("home/.var/app/com.valvesoftware.Steam/.local/share/Steam")
}

fn run(root: &Path, args: &[&str]) -> Output {
    app_env(root).args(args).output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn code(output: &Output) -> i32 {
    output.status.code().expect("terminated by a signal")
}

fn backups(config: &Path) -> usize {
    std::fs::read_dir(config.parent().unwrap())
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("localconfig.vdf.bak-")
        })
        .count()
}

/// The line Steam must end up with when there were no options before.
fn line() -> String {
    format!("\"{BIN}\" %command%")
}

/// Tests that start a stand-in `steam` process take turns with the rest: the
/// app can't tell whose Steam it is. `None` (skip) when a real one is open.
fn begin() -> Option<MutexGuard<'static, ()>> {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    if process_exists("steam") {
        eprintln!("skipped: a real Steam is running on this machine");
        return None;
    }
    Some(turn)
}

#[test]
fn apply_and_uninstall_leave_the_file_exactly_as_it_was() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("roundtrip");
    let config = make_steam(&native(&root), true, None);
    let original = std::fs::read_to_string(&config).unwrap();

    let output = run(&root, &["--apply"]);
    assert_eq!(code(&output), 0, "{}", stdout(&output));
    let applied = std::fs::read_to_string(&config).unwrap();
    assert!(
        applied.contains(&format!("\"LaunchOptions\"\t\t\"\\\"{BIN}\\\" %command%\"")),
        "{applied}"
    );
    assert_eq!(backups(&config), 1);

    // Idempotent: the second time there's nothing to do, and no second backup.
    let output = run(&root, &["--apply"]);
    assert_eq!(code(&output), 0);
    assert!(
        stdout(&output).contains("already configured"),
        "{}",
        stdout(&output)
    );
    assert_eq!(std::fs::read_to_string(&config).unwrap(), applied);
    assert_eq!(backups(&config), 1);

    let output = run(&root, &["--uninstall"]);
    assert_eq!(code(&output), 0, "{}", stdout(&output));
    assert_eq!(std::fs::read_to_string(&config).unwrap(), original);
}

#[test]
fn the_users_own_options_survive() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("options");
    let config = make_steam(
        &native(&root),
        true,
        Some("gamemoderun %command% -fullscreen"),
    );
    let original = std::fs::read_to_string(&config).unwrap();

    assert_eq!(code(&run(&root, &["--apply"])), 0);
    let applied = std::fs::read_to_string(&config).unwrap();
    assert!(
        applied.contains(&format!("gamemoderun \\\"{BIN}\\\" %command% -fullscreen")),
        "{applied}"
    );

    assert_eq!(code(&run(&root, &["--uninstall"])), 0);
    assert_eq!(std::fs::read_to_string(&config).unwrap(), original);
}

#[test]
fn a_dry_run_changes_nothing() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("dry");
    let config = make_steam(&native(&root), true, None);
    let original = std::fs::read_to_string(&config).unwrap();

    let output = run(&root, &["--apply", "--dry-run"]);
    assert_eq!(code(&output), 0, "{}", stdout(&output));
    assert!(stdout(&output).contains("Nothing was written"));
    assert_eq!(std::fs::read_to_string(&config).unwrap(), original);
    assert_eq!(backups(&config), 0);
}

#[test]
fn print_command_prints_only_the_line() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("print");
    make_steam(&native(&root), true, None);

    let output = run(&root, &["--print-command"]);
    assert_eq!(code(&output), 0);
    assert_eq!(stdout(&output).trim_end(), line());
}

#[test]
fn print_command_works_without_any_steam() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("print-nosteam");
    std::fs::create_dir_all(root.join("home")).unwrap();

    let output = run(&root, &["--print-command"]);
    assert_eq!(code(&output), 0);
    assert_eq!(stdout(&output).trim_end(), line());
}

#[test]
fn setup_reports_what_it_found() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("report");
    make_steam(&native(&root), true, None);

    let output = run(&root, &["--setup"]);
    assert_eq!(code(&output), 0);
    let text = stdout(&output);
    assert!(
        text.contains(&format!("Active account:    {ACCOUNT}")),
        "{text}"
    );
    assert!(text.contains("installed"), "{text}");
    assert!(text.contains(&line()), "{text}");
    assert!(
        !text.contains("Flatpak"),
        "a native Steam needs no sandbox note: {text}"
    );
}

#[test]
fn a_flatpak_steam_is_configured_and_the_sandbox_is_explained() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("flatpak");
    let config = make_steam(&flatpak(&root), true, None);

    let output = run(&root, &["--apply"]);
    assert_eq!(code(&output), 0, "{}", stdout(&output));
    assert!(std::fs::read_to_string(&config).unwrap().contains(BIN));

    let text = stdout(&output);
    assert!(text.contains("Flatpak"), "{text}");
    assert!(text.contains("flatpak override --user"), "{text}");
    assert!(text.contains("xdg-run/discord-ipc-0"), "{text}");
    let dir = Path::new(BIN).parent().unwrap().display().to_string();
    assert!(
        text.contains(&format!("--filesystem=\"{dir}\":ro")),
        "{text}"
    );
}

#[test]
fn with_two_steams_the_one_that_has_factorio_is_configured() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("both");
    let native_config = make_steam(&native(&root), false, None);
    let flatpak_config = make_steam(&flatpak(&root), true, None);
    let native_before = std::fs::read_to_string(&native_config).unwrap();

    assert_eq!(code(&run(&root, &["--apply"])), 0);
    assert!(std::fs::read_to_string(&flatpak_config)
        .unwrap()
        .contains(BIN));
    assert_eq!(
        std::fs::read_to_string(&native_config).unwrap(),
        native_before
    );
}

#[test]
fn the_legacy_dot_steam_location_is_found() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("legacy");
    let config = make_steam(&root.join("home/.steam/steam"), true, None);

    assert_eq!(code(&run(&root, &["--apply"])), 0);
    assert!(std::fs::read_to_string(&config).unwrap().contains(BIN));
}

#[test]
fn no_steam_is_exit_code_11() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("nosteam");
    std::fs::create_dir_all(root.join("home")).unwrap();

    let output = run(&root, &["--apply"]);
    assert_eq!(code(&output), 11);
    assert!(String::from_utf8_lossy(&output.stderr).contains("Steam not found"));
}

#[test]
fn steam_without_factorio_is_exit_code_11_and_is_left_alone() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("nofactorio");
    let config = make_steam(&native(&root), false, None);
    let original = std::fs::read_to_string(&config).unwrap();

    assert_eq!(code(&run(&root, &["--apply"])), 11);
    assert_eq!(std::fs::read_to_string(&config).unwrap(), original);
}

/// A stand-in for a running Steam: a process called `steam`. The thread
/// reaps it as soon as it dies, as the shell would; a zombie still has its
/// name and would look like a Steam that never closed.
struct FakeSteam {
    pid: u32,
}

impl FakeSteam {
    fn start(root: &Path) -> Self {
        let exe = root.join("fake/steam");
        fake_executable(&exe);
        let mut child = std::process::Command::new(&exe)
            .args(idle(300))
            .spawn()
            .unwrap();
        let pid = child.id();
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        let deadline = Instant::now() + Duration::from_secs(5);
        while !process_exists("steam") {
            assert!(
                Instant::now() < deadline,
                "the stand-in Steam never started"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        FakeSteam { pid }
    }

    fn kill(&self) {
        let _ = std::process::Command::new("sh")
            .args(["-c", &format!("kill {} 2>/dev/null", self.pid)])
            .status();
    }
}

impl Drop for FakeSteam {
    fn drop(&mut self) {
        self.kill();
    }
}

#[test]
fn with_steam_open_it_refuses_with_exit_code_10_and_changes_nothing() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("running");
    let config = make_steam(&native(&root), true, None);
    let original = std::fs::read_to_string(&config).unwrap();
    let _steam = FakeSteam::start(&root);

    assert_eq!(code(&run(&root, &["--apply"])), 10);
    assert_eq!(std::fs::read_to_string(&config).unwrap(), original);
}

#[test]
fn close_steam_asks_it_to_quit_applies_the_change_and_reopens_it() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("close");
    let steam_root = native(&root);
    let config = make_steam(&steam_root, true, None);
    let steam = FakeSteam::start(&root);

    // `steam.sh -shutdown` quits the stand-in; any other call records a start.
    let script = steam_root.join("steam.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nif [ \"$1\" = \"-shutdown\" ]; then kill {}; else touch '{}'; fi\n",
            steam.pid,
            root.join("steam-started").display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    let output = run(&root, &["--apply", "--close-steam", "--restart-steam"]);
    assert_eq!(code(&output), 0, "{}", stdout(&output));
    assert!(std::fs::read_to_string(&config).unwrap().contains(BIN));

    let deadline = Instant::now() + Duration::from_secs(5);
    while !root.join("steam-started").exists() {
        assert!(Instant::now() < deadline, "Steam was never started again");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn autostart_writes_and_removes_the_desktop_entry() {
    let Some(_turn) = begin() else { return };
    let root = tempdir("autostart");
    std::fs::create_dir_all(root.join("home")).unwrap();
    let entry = root.join("home/.config/autostart/Factorio Discord Rich Presence.desktop");

    assert_eq!(code(&run(&root, &["--autostart", "on"])), 0);
    let text = std::fs::read_to_string(&entry).unwrap();
    assert!(text.contains("Type=Application"), "{text}");
    assert!(text.contains(&format!("Exec={BIN} --tray")), "{text}");

    assert_eq!(code(&run(&root, &["--autostart", "off"])), 0);
    assert!(!entry.exists());
}
