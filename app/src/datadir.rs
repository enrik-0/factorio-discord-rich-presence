//! Where Factorio keeps its user data (`saves`, `script-output`,
//! `factorio-current.log`).
//!
//! The installer and Steam versions use the system folder (`%APPDATA%\Factorio`),
//! but the portable (zip) version keeps everything next to the game, and the
//! location can also be redirected with `--config`. Since that depends on the
//! very process being played, it is resolved every time Factorio is detected,
//! not once at startup.
//!
//! Priority, highest first:
//!   1. `factorio_data_dir` in `config.toml`
//!   2. `--config <file>` on the game's command line → `config.ini`
//!   3. `config-path.cfg` next to the game → `config.ini` → `write-data`
//!   4. the system folder

use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use tracing::debug;

/// Where the resolved folder came from, for `--check` / `--dump`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    ConfigToml,
    CommandLine,
    Portable,
    Default,
}

impl Origin {
    pub fn describe(self) -> &'static str {
        match self {
            Origin::ConfigToml => "config.toml",
            Origin::CommandLine => "--config on the game's command line",
            Origin::Portable => "portable install",
            Origin::Default => "default location",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDir {
    pub path: PathBuf,
    pub origin: Origin,
}

/// What is known about the running game: its executable and arguments
/// (without the program name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameProcess {
    pub exe: PathBuf,
    pub args: Vec<String>,
}

/// Resolves the data folder. `configured` is `factorio_data_dir` from
/// `config.toml` (empty = detect) and `game` the running process, if any.
pub fn resolve(configured: &str, game: Option<&GameProcess>) -> Result<DataDir> {
    if let Some(dir) = configured_dir(configured)? {
        return Ok(dir);
    }
    let system_write = system_write_dir()?;
    Ok(resolve_game(game, &system_write, &|path| {
        std::fs::read_to_string(path).ok()
    }))
}

/// The `config.toml` override, validated. `None` when it's empty.
pub fn configured_dir(configured: &str) -> Result<Option<DataDir>> {
    let configured = configured.trim();
    if configured.is_empty() {
        return Ok(None);
    }
    let path = PathBuf::from(configured);
    if !path.is_dir() {
        bail!("factorio_data_dir is not a directory: {}", path.display());
    }
    Ok(Some(DataDir {
        path,
        origin: Origin::ConfigToml,
    }))
}

/// Default location of Factorio's data folder: `%APPDATA%\Factorio` on
/// Windows, `~/.factorio` on Unix (where Factorio actually puts it on Linux).
#[cfg(windows)]
fn system_write_dir() -> Result<PathBuf> {
    let appdata =
        std::env::var("APPDATA").context("could not read %APPDATA% to locate Factorio")?;
    Ok(PathBuf::from(appdata).join("Factorio"))
}

#[cfg(unix)]
fn system_write_dir() -> Result<PathBuf> {
    let home = std::env::var("HOME").context("could not read $HOME to locate Factorio")?;
    Ok(PathBuf::from(home).join(".factorio"))
}

/// Everything after the `config.toml` override. `read` is injected so the
/// logic can be tested without touching the disk.
fn resolve_game(
    game: Option<&GameProcess>,
    system_write: &Path,
    read: &dyn Fn(&Path) -> Option<String>,
) -> DataDir {
    let default = || DataDir {
        path: normalize(system_write),
        origin: Origin::Default,
    };
    let Some(game) = game else {
        return default();
    };
    let Some(exe_dir) = game.exe.parent() else {
        return default();
    };
    // `<root>/bin/x64/factorio.exe`: the install root is two levels up.
    let root = exe_dir.parent().and_then(Path::parent);
    let places = Places {
        exe_dir,
        root,
        system_write,
    };

    // 2. An explicit config file on the command line.
    if let Some(config) = command_line_config(&game.args) {
        let config = PathBuf::from(config);
        if config.is_absolute() {
            if let Some(path) = write_data_from_ini(&config, &places, read) {
                return classify(path, system_write, Origin::CommandLine);
            }
        } else {
            debug!(config = %config.display(), "relative --config ignored: unknown working directory");
        }
    }

    // 3. The portable layout: `config-path.cfg` next to the game.
    let Some(root) = root else {
        return default();
    };
    let Some(text) = read(&root.join("config-path.cfg")) else {
        return default();
    };
    let settings = parse_config_path(&text);

    let from_ini = settings
        .config_path
        .as_deref()
        .map(|dir| places.expand(dir).join("config.ini"))
        .and_then(|ini| write_data_from_ini(&ini, &places, read));

    // Before the game has run once there is no config.ini yet: what the
    // game itself would generate is a system folder or its own root.
    let path = from_ini.unwrap_or_else(|| {
        if settings.use_system_dirs {
            normalize(system_write)
        } else {
            normalize(root)
        }
    });
    classify(path, system_write, Origin::Portable)
}

/// A folder equal to the system one is just the default location.
fn classify(path: PathBuf, system_write: &Path, origin: Origin) -> DataDir {
    if same_path(&path, system_write) {
        DataDir {
            path,
            origin: Origin::Default,
        }
    } else {
        DataDir { path, origin }
    }
}

/// The values behind the `__PATH__...__` placeholders Factorio accepts.
struct Places<'a> {
    exe_dir: &'a Path,
    root: Option<&'a Path>,
    system_write: &'a Path,
}

impl Places<'_> {
    fn expand(&self, value: &str) -> PathBuf {
        let mut text = value.replace("__PATH__executable__", &self.exe_dir.to_string_lossy());
        text = text.replace(
            "__PATH__system-write-data__",
            &self.system_write.to_string_lossy(),
        );
        if let Some(root) = self.root {
            // Only used for `read-data`, which we never need; this is the
            // layout of the standalone and Steam builds.
            text = text.replace(
                "__PATH__system-read-data__",
                &root.join("data").to_string_lossy(),
            );
        }
        normalize(Path::new(&text))
    }
}

/// `write-data` of a `config.ini`, expanded. `None` if the file is missing or
/// doesn't say.
fn write_data_from_ini(
    ini: &Path,
    places: &Places,
    read: &dyn Fn(&Path) -> Option<String>,
) -> Option<PathBuf> {
    let text = read(ini)?;
    let value = ini_value(&text, "path", "write-data")?;
    let path = places.expand(&value);
    if path.is_absolute() {
        Some(path)
    } else {
        debug!(value, "relative write-data ignored");
        None
    }
}

/// `--config <file>`, `--config=<file>` or `-c <file>` from the arguments.
fn command_line_config(args: &[String]) -> Option<String> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--config" || arg == "-c" {
            return iter.next().cloned();
        }
        if let Some(value) = arg.strip_prefix("--config=") {
            return Some(value.to_string());
        }
    }
    None
}

#[derive(Debug, Default, PartialEq, Eq)]
struct ConfigPathSettings {
    config_path: Option<String>,
    use_system_dirs: bool,
}

/// `config-path.cfg`: `key=value` lines, `#` comments.
fn parse_config_path(text: &str) -> ConfigPathSettings {
    let mut settings = ConfigPathSettings::default();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "config-path" if !value.is_empty() => settings.config_path = Some(value.to_string()),
            "use-system-read-write-data-directories" => {
                settings.use_system_dirs = value.eq_ignore_ascii_case("true");
            }
            _ => {}
        }
    }
    settings
}

/// First `key` of `[section]` in an INI text (`;` and `#` comments).
fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut in_section = false;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_section = name.trim().eq_ignore_ascii_case(section);
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim().eq_ignore_ascii_case(key) {
                let v = v.trim();
                return (!v.is_empty()).then(|| v.to_string());
            }
        }
    }
    None
}

/// Resolves `.` and `..` without touching the disk (the path may not exist
/// yet, and Factorio paths are written with `/../..`).
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(component);
                }
            }
            other => out.push(other),
        }
    }
    out
}

fn same_path(a: &Path, b: &Path) -> bool {
    let (a, b) = (normalize(a), normalize(b));
    if cfg!(windows) {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    } else {
        a == b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn p(text: &str) -> PathBuf {
        PathBuf::from(text)
    }

    #[cfg(windows)]
    const SYSTEM: &str = r"C:\Users\me\AppData\Roaming\Factorio";
    #[cfg(unix)]
    const SYSTEM: &str = "/home/me/.factorio";

    #[cfg(windows)]
    const ROOT: &str = r"D:\games\Factorio";
    #[cfg(unix)]
    const ROOT: &str = "/games/Factorio";

    fn exe() -> PathBuf {
        p(ROOT).join("bin").join("x64").join("factorio.exe")
    }

    fn game(args: &[&str]) -> GameProcess {
        GameProcess {
            exe: exe(),
            args: args.iter().map(|a| a.to_string()).collect(),
        }
    }

    /// Resolves against an in-memory "disk".
    fn resolve_with_files(game: Option<&GameProcess>, files: &[(PathBuf, &str)]) -> DataDir {
        let disk: HashMap<PathBuf, String> = files
            .iter()
            .map(|(path, text)| (normalize(path), text.to_string()))
            .collect();
        resolve_game(game, Path::new(SYSTEM), &|path| {
            disk.get(&normalize(path)).cloned()
        })
    }

    #[test]
    fn no_game_means_the_system_folder() {
        let dir = resolve_with_files(None, &[]);
        assert_eq!(dir.path, p(SYSTEM));
        assert_eq!(dir.origin, Origin::Default);
    }

    #[test]
    fn a_game_without_config_path_cfg_means_the_system_folder() {
        let dir = resolve_with_files(Some(&game(&[])), &[]);
        assert_eq!(dir.path, p(SYSTEM));
        assert_eq!(dir.origin, Origin::Default);
    }

    #[test]
    fn the_steam_layout_resolves_to_the_system_folder() {
        let files = [
            (
                p(ROOT).join("config-path.cfg"),
                "config-path=__PATH__system-write-data__/config\n\
                 # comment\n\
                 use-system-read-write-data-directories=true\n",
            ),
            (
                p(SYSTEM).join("config").join("config.ini"),
                "[path]\nread-data=__PATH__system-read-data__\nwrite-data=__PATH__system-write-data__\n",
            ),
        ];
        let dir = resolve_with_files(Some(&game(&[])), &files);
        assert_eq!(dir.path, p(SYSTEM));
        assert_eq!(dir.origin, Origin::Default);
    }

    #[test]
    fn the_portable_layout_resolves_next_to_the_game() {
        let files = [
            (
                p(ROOT).join("config-path.cfg"),
                "config-path=__PATH__executable__/../../config\n\
                 use-system-read-write-data-directories=false\n",
            ),
            (
                p(ROOT).join("config").join("config.ini"),
                "[path]\nread-data=__PATH__executable__/../../data\nwrite-data=__PATH__executable__/../..\n",
            ),
        ];
        let dir = resolve_with_files(Some(&game(&[])), &files);
        assert_eq!(dir.path, p(ROOT));
        assert_eq!(dir.origin, Origin::Portable);
    }

    #[test]
    fn portable_without_config_ini_yet_falls_back_to_the_install_root() {
        let files = [(
            p(ROOT).join("config-path.cfg"),
            "config-path=__PATH__executable__/../../config\n\
             use-system-read-write-data-directories=false\n",
        )];
        let dir = resolve_with_files(Some(&game(&[])), &files);
        assert_eq!(dir.path, p(ROOT));
        assert_eq!(dir.origin, Origin::Portable);
    }

    #[test]
    fn use_system_dirs_without_config_ini_is_the_default_location() {
        let files = [(
            p(ROOT).join("config-path.cfg"),
            "config-path=__PATH__system-write-data__/config\n\
             use-system-read-write-data-directories=true\n",
        )];
        let dir = resolve_with_files(Some(&game(&[])), &files);
        assert_eq!(dir.path, p(SYSTEM));
        assert_eq!(dir.origin, Origin::Default);
    }

    #[test]
    fn write_data_can_point_anywhere() {
        #[cfg(windows)]
        let elsewhere = r"E:\factorio-data";
        #[cfg(unix)]
        let elsewhere = "/data/factorio";
        let ini = format!("[path]\nwrite-data={elsewhere}\n");
        let files = [
            (
                p(ROOT).join("config-path.cfg"),
                "config-path=__PATH__executable__/../../config\n",
            ),
            (p(ROOT).join("config").join("config.ini"), ini.as_str()),
        ];
        let dir = resolve_with_files(Some(&game(&[])), &files);
        assert_eq!(dir.path, p(elsewhere));
        assert_eq!(dir.origin, Origin::Portable);
    }

    #[test]
    fn the_command_line_config_wins_over_config_path_cfg() {
        #[cfg(windows)]
        let custom = r"D:\custom\config.ini";
        #[cfg(unix)]
        let custom = "/custom/config.ini";
        let files = [
            (
                p(ROOT).join("config-path.cfg"),
                "config-path=__PATH__executable__/../../config\n",
            ),
            (
                p(ROOT).join("config").join("config.ini"),
                "[path]\nwrite-data=/ignored\n",
            ),
            (
                p(custom),
                "[path]\nwrite-data=__PATH__executable__/../../mydata\n",
            ),
        ];
        let dir = resolve_with_files(Some(&game(&["--config", custom])), &files);
        assert_eq!(dir.path, p(ROOT).join("mydata"));
        assert_eq!(dir.origin, Origin::CommandLine);
    }

    #[test]
    fn an_unreadable_command_line_config_falls_through() {
        let dir = resolve_with_files(Some(&game(&["--config", "/nope/config.ini"])), &[]);
        assert_eq!(dir.origin, Origin::Default);
    }

    #[test]
    fn a_relative_command_line_config_is_ignored() {
        let files = [(p("config.ini"), "[path]\nwrite-data=/somewhere\n")];
        let dir = resolve_with_files(Some(&game(&["--config", "config.ini"])), &files);
        assert_eq!(dir.origin, Origin::Default);
    }

    #[test]
    fn command_line_config_forms() {
        let args = |list: &[&str]| list.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        assert_eq!(
            command_line_config(&args(&["--config", "a.ini"])).as_deref(),
            Some("a.ini")
        );
        assert_eq!(
            command_line_config(&args(&["--config=a.ini"])).as_deref(),
            Some("a.ini")
        );
        assert_eq!(
            command_line_config(&args(&["--start-server", "x", "-c", "a.ini"])).as_deref(),
            Some("a.ini")
        );
        assert_eq!(command_line_config(&args(&["--mp-connect", "h"])), None);
        assert_eq!(command_line_config(&args(&["--config"])), None);
    }

    #[test]
    fn config_path_cfg_parsing() {
        let text = "\u{feff}# header\n\nconfig-path = __PATH__executable__/../../config \n\
                    use-system-read-write-data-directories=TRUE\n";
        let settings = parse_config_path(text);
        assert_eq!(
            settings.config_path.as_deref(),
            Some("__PATH__executable__/../../config")
        );
        assert!(settings.use_system_dirs);
        assert_eq!(parse_config_path(""), ConfigPathSettings::default());
    }

    #[test]
    fn ini_parsing_ignores_comments_and_other_sections() {
        let text = "; write-data=/commented\n[other]\nwrite-data=/wrong\n\
                    [PATH]\n; write-data=/commented-too\nread-data=/r\nWrite-Data = /right\n";
        assert_eq!(
            ini_value(text, "path", "write-data").as_deref(),
            Some("/right")
        );
        assert_eq!(
            ini_value("[path]\nwrite-data=\n", "path", "write-data"),
            None
        );
        assert_eq!(ini_value("[path]\n", "path", "write-data"), None);
    }

    #[test]
    fn normalize_resolves_dots() {
        assert_eq!(
            normalize(&p(ROOT).join("bin").join("x64").join("../..").join("config")),
            p(ROOT).join("config")
        );
    }

    #[test]
    fn configured_dir_validation() {
        assert!(configured_dir("  ").unwrap().is_none());
        assert!(configured_dir("/definitely/not/here").is_err());
        let here = std::env::temp_dir();
        let dir = configured_dir(&here.to_string_lossy()).unwrap().unwrap();
        assert_eq!(dir.origin, Origin::ConfigToml);
        assert_eq!(dir.path, here);
    }
}
