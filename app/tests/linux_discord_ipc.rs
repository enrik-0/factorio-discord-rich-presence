//! End-to-end: the real binary talking to a fake Discord over a Unix socket.
//!
//! The fake plays Discord's side of the IPC protocol (frames of
//! `opcode: u32 LE, length: u32 LE, JSON`), the "game" is a copy of `sleep`
//! named `factorio`, and the mod's `state.json` is written by hand. What's
//! asserted is what Discord would actually receive.
#![cfg(unix)]

mod common;

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use common::{app, fake_executable, idle, process_exists, tempdir, Guard};
use serde_json::Value;

const STATE: &str = r#"{
    "schema": 2, "seq": 1,
    "player": {"name": "tester", "controller": "character"},
    "game": {"multiplayer": false, "players_online": 1, "ticks_played": 3600, "session_ticks": 600},
    "mods": {"count": 0},
    "surface": {"name": "nauvis", "kind": "planet", "planet": "nauvis"},
    "research": {"current": "automation", "current_label": "Automation",
                 "progress": 0.5, "done": 3, "total": 10}
}"#;

const CONFIG: &str = "check_updates = false\n";

#[derive(Debug)]
struct Frame {
    opcode: u32,
    json: Value,
}

impl Frame {
    /// `SET_ACTIVITY` with an activity (not a clear).
    fn is_activity(&self) -> bool {
        self.set_activity()
            .is_some_and(|activity| !activity.is_null())
    }

    fn is_clear(&self) -> bool {
        self.set_activity().is_some_and(Value::is_null)
    }

    fn set_activity(&self) -> Option<&Value> {
        (self.json["cmd"] == "SET_ACTIVITY").then(|| &self.json["args"]["activity"])
    }

    fn text(&self, field: &str) -> String {
        self.json["args"]["activity"][field]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }
}

fn read_frame(stream: &mut UnixStream) -> Option<Frame> {
    let mut header = [0u8; 8];
    stream.read_exact(&mut header).ok()?;
    let opcode = u32::from_le_bytes(header[..4].try_into().unwrap());
    let length = u32::from_le_bytes(header[4..].try_into().unwrap());
    let mut body = vec![0u8; length as usize];
    stream.read_exact(&mut body).ok()?;
    Some(Frame {
        opcode,
        json: serde_json::from_slice(&body).ok()?,
    })
}

fn write_frame(stream: &mut UnixStream, opcode: u32, json: &Value) {
    let body = json.to_string();
    let mut frame = Vec::new();
    frame.extend_from_slice(&opcode.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(body.as_bytes());
    let _ = stream.write_all(&frame);
}

/// Discord's side: accepts connections on `discord-ipc-0`, answers the
/// handshake the way Discord does, and reports every frame it receives.
fn fake_discord(run_dir: &Path) -> Receiver<Frame> {
    std::fs::create_dir_all(run_dir).unwrap();
    let listener = UnixListener::bind(run_dir.join("discord-ipc-0")).unwrap();
    let (tx, rx) = mpsc::channel();

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let mut stream = stream;
                while let Some(frame) = read_frame(&mut stream) {
                    if frame.opcode == 0 {
                        write_frame(
                            &mut stream,
                            1,
                            &serde_json::json!({"cmd": "DISPATCH", "evt": "READY", "data": {}}),
                        );
                    }
                    if tx.send(frame).is_err() {
                        break;
                    }
                }
            });
        }
    });
    rx
}

/// The first frame that satisfies `wanted`, discarding the ones before it.
fn wait_for(rx: &Receiver<Frame>, timeout: Duration, wanted: impl Fn(&Frame) -> bool) -> Frame {
    let deadline = Instant::now() + timeout;
    let mut seen = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(frame) if wanted(&frame) => return frame,
            Ok(frame) => seen.push(frame),
            Err(_) => panic!("no matching frame within {timeout:?}; received: {seen:#?}"),
        }
    }
}

/// A home with the mod's state file and a config that doesn't phone GitHub.
fn prepare(root: &Path) -> std::path::PathBuf {
    let state = root.join("home/.factorio/script-output/discord-rp");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("state.json"), STATE).unwrap();
    let config = root.join("config.toml");
    std::fs::write(&config, CONFIG).unwrap();
    config
}

/// The app picks the lowest-PID process called `factorio`, so two tests with
/// a stand-in game running at once would see each other's: they take turns.
/// `None` (skip the test) when a real Factorio is open on this machine.
fn begin() -> Option<MutexGuard<'static, ()>> {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    if process_exists("factorio") {
        eprintln!("skipped: a real Factorio is running on this machine");
        return None;
    }
    Some(turn)
}

#[test]
fn publishes_the_activity_discord_would_show_and_clears_it_when_the_game_closes() {
    let Some(_turn) = begin() else {
        return;
    };
    let root = tempdir("publish");
    let config = prepare(&root);
    let discord = fake_discord(&root.join("run"));

    let game = root.join("game/bin/x64/factorio");
    fake_executable(&game);
    let mut factorio = Guard(
        std::process::Command::new(&game)
            .args(idle(120))
            .spawn()
            .unwrap(),
    );

    let _app = Guard(
        app(&root)
            .args(["--console", "--config"])
            .arg(&config)
            .spawn()
            .unwrap(),
    );

    let handshake = wait_for(&discord, Duration::from_secs(20), |f| f.opcode == 0);
    assert_eq!(handshake.json["v"], 1);
    assert_eq!(handshake.json["client_id"], "123456789012345678");

    let activity = wait_for(&discord, Duration::from_secs(20), Frame::is_activity);
    let (details, state) = (activity.text("details"), activity.text("state"));
    assert!(
        details.to_lowercase().contains("nauvis"),
        "details: {details:?}"
    );
    assert!(state.contains("Automation"), "state: {state:?}");
    assert!(state.contains("50%"), "state: {state:?}");

    // The game closes: the card has to go away instead of staying on the profile.
    factorio.0.kill().unwrap();
    factorio.0.wait().unwrap();
    wait_for(&discord, Duration::from_secs(20), Frame::is_clear);
}

#[test]
fn launcher_mode_starts_the_game_publishes_and_exits_with_it() {
    let Some(_turn) = begin() else {
        return;
    };
    let root = tempdir("launcher");
    let config = prepare(&root);
    let discord = fake_discord(&root.join("run"));

    let game = root.join("game/bin/x64/factorio");
    fake_executable(&game);

    // What Steam does with `"…/factorio-discord-rp" %command%`.
    let mut launcher = Guard(
        app(&root)
            .arg("--config")
            .arg(&config)
            .arg(&game)
            .args(idle(5))
            .spawn()
            .unwrap(),
    );

    wait_for(&discord, Duration::from_secs(20), Frame::is_activity);
    wait_for(&discord, Duration::from_secs(30), Frame::is_clear);

    // And it closes by itself shortly after the game does (10 s of grace).
    let deadline = Instant::now() + Duration::from_secs(40);
    let status = loop {
        if let Some(status) = launcher.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "the launcher never exited");
        std::thread::sleep(Duration::from_millis(200));
    };
    assert!(status.success(), "exit status: {status}");
}

#[test]
fn it_connects_when_discord_is_opened_after_the_game() {
    let Some(_turn) = begin() else {
        return;
    };
    let root = tempdir("late");
    let config = prepare(&root);
    std::fs::create_dir_all(root.join("run")).unwrap();

    let game = root.join("game/bin/x64/factorio");
    fake_executable(&game);
    let _factorio = Guard(
        std::process::Command::new(&game)
            .args(idle(120))
            .spawn()
            .unwrap(),
    );
    let _app = Guard(
        app(&root)
            .args(["--console", "--config"])
            .arg(&config)
            .spawn()
            .unwrap(),
    );

    // No Discord yet: the app has to keep retrying quietly, not give up.
    std::thread::sleep(Duration::from_secs(4));
    let discord = fake_discord(&root.join("run"));

    wait_for(&discord, Duration::from_secs(30), Frame::is_activity);
}

#[test]
fn it_publishes_nothing_while_there_is_no_game() {
    let Some(_turn) = begin() else {
        return;
    };
    let root = tempdir("nogame");
    let config = prepare(&root);
    let discord = fake_discord(&root.join("run"));

    let _app = Guard(
        app(&root)
            .args(["--console", "--config"])
            .arg(&config)
            .spawn()
            .unwrap(),
    );

    // A state file from an earlier session must not put a card up by itself.
    assert!(
        discord.recv_timeout(Duration::from_secs(6)).is_err(),
        "something was sent to Discord with no Factorio running"
    );
}
