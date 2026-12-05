-- The companion app version that ships with this mod release.
--
-- A mod can't read anything from outside the game, so it can't know which app
-- is installed: the in-game reminder compares this to the version the player
-- has confirmed (see reminder.lua). Bump it on each mod release that comes
-- with a newer app. The release workflow checks it against the workspace
-- version in Cargo.toml.
return {
  COMPANION_APP_VERSION = "0.9.0",
  URL = "https://github.com/enrik-0/factorio-discord-rich-presence/releases/latest",
}
