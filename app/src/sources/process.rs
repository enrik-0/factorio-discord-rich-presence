//! Detection of the Factorio process.
//!
//! This is the master condition: with no live process there's nothing to
//! publish, and the activity must be cleared so the profile isn't left
//! hanging.

use std::time::{Duration, Instant};

use sysinfo::{
    Pid, Process, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind,
};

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

        let candidates: Vec<(Pid, &Process)> = self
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
            .map(|(pid, process)| (*pid, process))
            .collect();
        let args: Vec<(Pid, Vec<String>)> = candidates
            .iter()
            .map(|(pid, process)| {
                let args = process
                    .cmd()
                    .iter()
                    .skip(1)
                    .map(|arg| arg.to_string_lossy().into_owned())
                    .collect();
                (*pid, args)
            })
            .collect();

        // With several instances (a headless server next to the client) the
        // client is picked; see `pick_game`.
        self.game = pick_game(&args).map(|index| GameProcess {
            // Unreadable (access denied): an empty path resolves to no
            // portable layout, i.e. the default folder.
            exe: candidates[index]
                .1
                .exe()
                .map(|p| p.to_path_buf())
                .unwrap_or_default(),
            args: args[index].1.clone(),
        });
    }
}

/// Command-line flags that make Factorio run as a headless server.
const SERVER_FLAGS: &[&str] = &[
    "--start-server",
    "--start-server-load-latest",
    "--start-server-load-scenario",
];

/// Index of the process to follow among `(pid, args)` candidates: clients
/// (no server flag) before servers, and the lowest PID among equals so the
/// choice doesn't flip between polls.
fn pick_game(candidates: &[(Pid, Vec<String>)]) -> Option<usize> {
    candidates
        .iter()
        .enumerate()
        .min_by_key(|(_, (pid, args))| {
            let is_server = args.iter().any(|arg| SERVER_FLAGS.contains(&arg.as_str()));
            (is_server, *pid)
        })
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(pid: u32, args: &[&str]) -> (Pid, Vec<String>) {
        (
            Pid::from_u32(pid),
            args.iter().map(|arg| arg.to_string()).collect(),
        )
    }

    #[test]
    fn the_client_wins_over_a_server_with_a_lower_pid() {
        let list = [
            candidate(10, &["--start-server", "save.zip"]),
            candidate(20, &[]),
        ];
        assert_eq!(pick_game(&list), Some(1));
    }

    #[test]
    fn every_server_flag_counts() {
        for flag in SERVER_FLAGS {
            let list = [
                candidate(5, &[flag]),
                candidate(9, &["--mod-directory", "x"]),
            ];
            assert_eq!(pick_game(&list), Some(1), "{flag}");
        }
    }

    #[test]
    fn among_equals_the_lowest_pid_wins() {
        let clients = [candidate(30, &[]), candidate(12, &[]), candidate(40, &[])];
        assert_eq!(pick_game(&clients), Some(1));
        let servers = [
            candidate(30, &["--start-server-load-latest"]),
            candidate(12, &["--start-server-load-scenario", "s"]),
        ];
        assert_eq!(pick_game(&servers), Some(1));
    }

    #[test]
    fn no_candidates_means_no_game() {
        assert_eq!(pick_game(&[]), None);
    }
}
