//! Detection of the Factorio process.
//!
//! This is the master condition: with no live process there's nothing to
//! publish, and the activity must be cleared so the profile isn't left
//! hanging.

use std::time::{Duration, Instant};

use sysinfo::{ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};

use crate::datadir::GameProcess;

/// Executable names depending on platform and installation.
const EXECUTABLES: &[&str] = &["factorio.exe", "factorio"];

/// Enumerating processes isn't free; no more resolution than this is needed.
const REFRESH_EVERY: Duration = Duration::from_secs(2);

pub struct ProcessWatcher {
    system: System,
    game: Option<GameProcess>,
    last_refresh: Option<Instant>,
}

impl Default for ProcessWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessWatcher {
    pub fn new() -> Self {
        Self {
            system: System::new(),
            game: None,
            last_refresh: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.game.is_some()
    }

    /// The running game's executable and arguments, when the system lets us
    /// read them. `None` when Factorio isn't running.
    pub fn game(&self) -> Option<&GameProcess> {
        self.game.as_ref()
    }

    pub fn poll(&mut self) {
        if let Some(last) = self.last_refresh {
            if last.elapsed() < REFRESH_EVERY {
                return;
            }
        }
        self.last_refresh = Some(Instant::now());

        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_exe(UpdateKind::OnlyIfNotSet)
                .with_cmd(UpdateKind::OnlyIfNotSet),
        );

        // With several instances (a headless server next to the client) the
        // lowest PID is picked, so the choice doesn't flip between polls.
        self.game = self
            .system
            .processes()
            .iter()
            .filter(|(_, process)| {
                // A zombie (exited, not yet collected by its parent) keeps its
                // name but isn't the game any more.
                if process.status() == ProcessStatus::Zombie {
                    return false;
                }
                let name = process.name().to_string_lossy().to_ascii_lowercase();
                EXECUTABLES.iter().any(|candidate| name == *candidate)
            })
            .min_by_key(|(pid, _)| **pid)
            .map(|(_, process)| GameProcess {
                // Unreadable (access denied): an empty path resolves to no
                // portable layout, i.e. the default folder.
                exe: process.exe().map(|p| p.to_path_buf()).unwrap_or_default(),
                args: process
                    .cmd()
                    .iter()
                    .skip(1)
                    .map(|arg| arg.to_string_lossy().into_owned())
                    .collect(),
            });
    }
}
