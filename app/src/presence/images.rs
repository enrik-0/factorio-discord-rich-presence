//! The card's pictures: a large one for where the player is, and a small
//! status badge in its corner.
//!
//! The images live in this repository (`assets/discord/`: the game's own
//! starmap planets and platform icon, plus two drawn badges; built by
//! `scripts/make_discord_icons.py`) and are passed to Discord as URLs, which
//! it fetches itself. That way nothing has to be uploaded to the Discord
//! developer portal, and they work with any Application ID.

use crate::config::Config;
use crate::model::GameState;
use crate::presence::layout;

/// Locations with their own picture. Anything else (planets from mods)
/// falls back to the configured asset.
const PLANETS: &[&str] = &["nauvis", "vulcanus", "gleba", "fulgora", "aquilo"];

/// Idle time from which the AFK badge appears.
const AFK_BADGE_SECS: i64 = 5 * 60;

/// `https://raw.githubusercontent.com/<owner>/<repo>/main/assets/discord/`,
/// derived from the `repository` field of `Cargo.toml`.
pub fn default_base_url() -> String {
    let repo = env!("CARGO_PKG_REPOSITORY")
        .trim_end_matches('/')
        .trim_start_matches("https://github.com/");
    format!("https://raw.githubusercontent.com/{repo}/main/assets/discord/")
}

fn url(config: &Config, name: &str) -> String {
    let base = config.images_base_url.trim();
    let base = if base.is_empty() {
        default_base_url()
    } else if base.ends_with('/') {
        base.to_string()
    } else {
        format!("{base}/")
    };
    format!("{base}{name}.png")
}

/// The large picture: the planet or the platform, or else the configured
/// asset. An empty `large_image` in `config.toml` still means "no picture".
pub fn large_image(state: &GameState, config: &Config) -> Option<String> {
    let asset = config.large_image.trim();
    if asset.is_empty() {
        return None;
    }
    if config.card_images {
        if let Some(name) = location_picture(state) {
            return Some(url(config, name));
        }
    }
    Some(asset.to_string())
}

fn location_picture(state: &GameState) -> Option<&'static str> {
    let surface = state.surface.as_ref()?;
    match surface.kind.as_str() {
        "platform" => Some("platform"),
        "planet" => {
            let planet = surface.planet.as_deref()?;
            PLANETS.iter().find(|known| **known == planet).copied()
        }
        _ => None,
    }
}

/// The small badge and its tooltip: AFK first (it's the more useful thing to
/// know), then multiplayer. Each one only if the player shows that field.
pub fn small_image(state: &GameState, config: &Config) -> Option<(String, String)> {
    if !config.card_images || config.large_image.trim().is_empty() {
        // Discord only shows the small picture on top of a large one.
        return None;
    }
    let display = state.display();

    if display.afk {
        if let Some(secs) = state.afk_secs().filter(|secs| *secs >= AFK_BADGE_SECS) {
            return Some((
                url(config, "afk"),
                format!("AFK {}", layout::format_afk(secs)),
            ));
        }
    }
    if display.mode && state.multiplayer == Some(true) {
        return Some((url(config, "multiplayer"), layout::mode_label(state)));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Display, Surface};

    fn on(kind: &str, planet: Option<&str>) -> GameState {
        GameState {
            running: true,
            surface: Some(Surface {
                name: planet.unwrap_or("platform-1").into(),
                kind: kind.into(),
                planet: planet.map(Into::into),
                platform: None,
            }),
            ..Default::default()
        }
    }

    fn config() -> Config {
        Config {
            images_base_url: "https://example.com/img".into(),
            ..Config::default()
        }
    }

    #[test]
    fn each_known_planet_has_its_picture() {
        assert_eq!(
            large_image(&on("planet", Some("gleba")), &config()).as_deref(),
            Some("https://example.com/img/gleba.png")
        );
        assert_eq!(
            large_image(&on("platform", None), &config()).as_deref(),
            Some("https://example.com/img/platform.png")
        );
    }

    #[test]
    fn unknown_places_fall_back_to_the_asset() {
        assert_eq!(
            large_image(&on("planet", Some("tenebris")), &config()).as_deref(),
            Some("factorio")
        );
        assert_eq!(
            large_image(&on("other", None), &config()).as_deref(),
            Some("factorio")
        );
    }

    #[test]
    fn pictures_can_be_turned_off() {
        let config = Config {
            card_images: false,
            ..config()
        };
        assert_eq!(
            large_image(&on("planet", Some("gleba")), &config).as_deref(),
            Some("factorio")
        );
        assert_eq!(small_image(&on("planet", Some("gleba")), &config), None);
    }

    #[test]
    fn the_default_url_points_at_the_repository() {
        assert!(default_base_url().starts_with("https://raw.githubusercontent.com/"));
        assert!(default_base_url().ends_with("/main/assets/discord/"));
    }

    #[test]
    fn afk_wins_over_multiplayer_but_only_after_a_while() {
        let mut state = on("planet", Some("nauvis"));
        state.multiplayer = Some(true);
        state.players_online = Some(3);
        state.display = Some(Display {
            afk: true,
            ..Display::default()
        });

        state.afk_ticks = Some(60 * 60); // 1 min: not yet
        let (image, text) = small_image(&state, &config()).unwrap();
        assert_eq!(image, "https://example.com/img/multiplayer.png");
        assert_eq!(text, "Multiplayer (3)");

        state.afk_ticks = Some(60 * 60 * 12); // 12 min
        let (image, _) = small_image(&state, &config()).unwrap();
        assert_eq!(image, "https://example.com/img/afk.png");
    }

    #[test]
    fn singleplayer_and_active_means_no_badge() {
        let mut state = on("planet", Some("nauvis"));
        state.multiplayer = Some(false);
        assert_eq!(small_image(&state, &config()), None);
    }
}
