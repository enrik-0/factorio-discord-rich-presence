//! Helpers shared by the Linux integration tests. They run the real binary
//! against a fake home, a fake Discord and a stand-in game process, so none
//! of them touches the machine's own configuration.
#![cfg(unix)]
#![allow(dead_code, reason = "each test file uses a different subset")]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

/// The application under test.
pub const BIN: &str = env!("CARGO_BIN_EXE_factorio-discord-rp");

/// A fresh, empty directory for one test.
pub fn tempdir(tag: &str) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "drp-it-{tag}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A command that runs the application with `HOME` and the Discord socket
/// directory redirected into `root`, and nothing else of the real
/// environment that could leak in.
pub fn app_env(root: &Path) -> Command {
    let mut command = Command::new(BIN);
    command
        .env("HOME", root.join("home"))
        .env("XDG_RUNTIME_DIR", root.join("run"))
        .env("FACTORIO_DRP_APP_ID", "123456789012345678")
        .env_remove("XDG_DATA_HOME")
        .env_remove("TMPDIR")
        .env_remove("TMP")
        .env_remove("TEMP")
        .env_remove("SNAP");
    command
}

/// Like [`app_env`], with its output thrown away: for processes that stay running.
pub fn app(root: &Path) -> Command {
    let mut command = app_env(root);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn find_in_path(name: &str) -> PathBuf {
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("`{name}` not found in PATH"))
}

/// A copy of the shell under another name. The kernel names a process after
/// the file it was started from, which is all the app looks at. (`sleep`
/// can't be copied: on some systems it's one multi-call binary that works out
/// what to be from its name.) Run it with [`idle`].
pub fn fake_executable(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::copy(find_in_path("sh"), path).unwrap();
}

/// Arguments that make [`fake_executable`] stay alive for `seconds`. The
/// trailing `exit` keeps the shell from replacing itself with `sleep`, which
/// would change the process name.
pub fn idle(seconds: u32) -> [String; 2] {
    ["-c".into(), format!("sleep {seconds}; exit 0")]
}

/// Kills the child when the test ends, however it ends.
pub struct Guard(pub Child);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Is a process with exactly this name already running on the machine?
pub fn process_exists(name: &str) -> bool {
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| std::fs::read_to_string(entry.path().join("comm")).ok())
        .any(|comm| comm.trim() == name)
}
