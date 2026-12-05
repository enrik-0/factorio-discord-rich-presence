**English** | [Español](README.es.md)

# Factorio Discord Rich Presence

[![Mod downloads](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fmods.factorio.com%2Fapi%2Fmods%2Fdiscord-rich-presence&query=%24.downloads_count&color=orange&label=mod%20downloads)](https://mods.factorio.com/mod/discord-rich-presence)

Shows what you're playing in Factorio on your Discord profile: the save, the planet,
the research in progress, how many technologies you have, and how long you've played.

## Why two pieces

Factorio's Lua sandbox has no sockets, no HTTP, and no filesystem access outside
`script-output`, and the developers have said it never will, because it would break
determinism in multiplayer. So:

- **The mod** collects the state and writes it to `script-output/discord-rp/state.json`.
- **The app** reads that file and talks to Discord's IPC.

## Requirements

- Windows or Linux, and Factorio **2.0** or later. Factorio mods can only target one
  Factorio version at a time (no ranges), so each Mod Portal release of the mod is
  pinned to one; the portal serves you whichever release matches your installed
  Factorio automatically.
- On Windows, if you play Factorio through Steam, nothing else is needed: the installer
  detects it on its own. Linux support is newer and more manual — see
  [Installation (Linux)](#installation-linux) below.

## Installation (Windows)

1. Download the installer (`FactorioDiscordRP-Setup-*.exe`) from
   [Releases](https://github.com/enrik-0/factorio-discord-rich-presence/releases) and
   run it. It's an unsigned installer, so Windows may warn with
   *"Windows protected your PC"*: click **More info → Run anyway**.
2. Choose how you play Factorio:
   - **Steam, automatic** (recommended): the installer sets Factorio's launch options
     for you. The app opens when you launch the game and closes with it.
   - **Steam, manual**: the installer shows you the full line to paste yourself into
     Steam → Factorio → Properties → Launch Options.
   - **Without Steam**: see [Installation without Steam](#installation-without-steam).
3. Install the «Discord Rich Presence» mod from the
   [Mod Portal](https://mods.factorio.com/mod/discord-rich-presence) or from the game
   itself, under *Mods*. Without it, the app still works in degraded mode: it publishes
   the save name and playtime, but not the planet or research.
4. Play. Check the card **from another Discord account**: your own profile doesn't show
   it in full.

To uninstall, use *Add or remove programs*: it also removes whatever it put in Steam's
launch options, without touching the rest of your options.

In-game, `/drp-debug` prints the data the mod is publishing, to check it against the
technology tree.

## Installation without Steam

If you play the Factorio you downloaded from factorio.com (installer or portable zip),
run the same installer and pick **Without Steam**. It doesn't touch Steam: it adds the
app to Windows startup and starts it right away, in the system tray. From then on the
app waits quietly, publishes while Factorio is open and clears your card when you close
it. You can turn "Start with Windows" off from the tray menu.

The app finds Factorio's data folder by itself, whichever way it's installed:

- **Installer version**: `%APPDATA%\Factorio`, as usual.
- **Portable (zip) version**: the app reads the game's own configuration
  (`config-path.cfg` and `config.ini` next to it, or the `--config` option of the game's
  command line), so it follows the data wherever you put it, even on a USB drive. It
  looks again every time the game starts.
- To force a folder, set `factorio_data_dir` in `config.toml`; it wins over everything
  else.

`factorio-discord-rp --check` shows which folder it found and why. Install the mod as
usual: in a portable install, put it in the game's own `mods` folder (or install it from
the game's *Mods* menu).

## Installation (Linux)

Linux support is newer and more manual than Windows: there's no installer, no automatic
Steam configuration, and no system tray icon yet — the app just runs quietly in the
background and logs to a file.

1. Download `factorio-discord-rp-linux-x86_64-*.tar.gz` from
   [Releases](https://github.com/enrik-0/factorio-discord-rich-presence/releases) and
   extract it somewhere permanent. Make sure the binary is executable
   (`chmod +x factorio-discord-rp`).
2. In Steam → Factorio → Properties → Launch Options, add:
   ```
   "/path/to/factorio-discord-rp" %command%
   ```
   (with the real path to wherever you extracted it). The app launches Factorio,
   publishes while it stays open, and closes itself shortly after you close it.
3. Install the «Discord Rich Presence» mod, same as above — from the
   [Mod Portal](https://mods.factorio.com/mod/discord-rich-presence) or from the game
   itself.
4. Play. Check the card **from another Discord account**.

No Application ID setup is needed for normal use, same as on Windows. To stop using it,
just remove that line from the launch options and delete the binary — there's nothing
else installed anywhere.

`factorio-discord-rp --check` from a terminal reports what it can find (paths,
Application ID) without touching Discord; logs go to
`~/.local/share/factorio-discord-rp/factorio-discord-rp.log`.

## Mod settings

**You choose what's shown, from inside the game.** The state file never leaves your
computer, so choosing what to show is also the privacy control: the only thing anyone
else sees is the Discord card.

Every field has a fixed slot, stated in its setting's description, so no checkbox can be
turned on without anything showing up.

| Setting | Slot | Default |
|---|---|---|
| Save name | line 1 | yes |
| Planet | line 1 | yes |
| Space platform name | line 1 | yes |
| Main modpack | line 1 | no |
| Current research | line 2 | yes |
| Science per minute (SPM) | line 2 | always, hidden while zero |
| Technology counter | on hover | yes |
| Evolution factor | on hover | no |
| Rockets launched | on hover | yes, hidden while zero |
| Mod count | on hover | no |
| Singleplayer / multiplayer | on hover | yes |
| My player name | on hover | no |
| Server address | on hover | **no** |
| "Get the mod" button | under the card | yes |
| Timer | — | save playtime |

Settings are **per player**, so in multiplayer everyone decides their own. The write
interval is global, because the timer is unique to the whole save.

If a slot goes over Discord's 128 characters, lower-priority fields get dropped instead
of cutting off mid-word.

### Advanced mode: templates

If you'd rather decide the layout yourself, define a `[templates]` section in
`config.toml`. Then the templates take over and the mod's checkboxes are ignored — the
two can't both be in charge. See `app/config.example.toml`.

## Privacy

The server address has a **double lock**: it needs to be turned on both in the mod's
settings *and* in `config.toml`. It's the only field that exposes anything from outside
the game, so the app keeps a veto over the mod.

Everything else is controlled from the mod's settings, in-game.

**Update check.** Once a day the app asks GitHub (`api.github.com`) whether a newer
version has been released, and if so shows it in the tray menu (and in the log). Nothing
about you or your game is sent: it's a plain request for the list of releases. Turn it
off with `check_updates = false` in `config.toml`.

## License

[MIT](LICENSE)
