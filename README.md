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
  detects it on its own. On Linux, Steam is set up with a command — see
  [Installation (Linux)](#installation-linux) below (experimental).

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

The Linux version has no installer and no system tray icon yet: the app runs quietly in
the background and writes its log to a file. Everything else, including setting up
Steam, works from the command line.

> **Experimental.** The Linux build is tested automatically on Linux against a simulated
> Discord and simulated Steam configurations (native and Flatpak), but it hasn't been
> tried on a real desktop with a real Steam yet. If something doesn't work for you, or if
> it does, please say so in
> [issue #13](https://github.com/enrik-0/factorio-discord-rich-presence/issues/13): it's
> the one thing that can't be checked without a real Linux machine.

1. Download `factorio-discord-rp-linux-x86_64-*.tar.gz` from
   [Releases](https://github.com/enrik-0/factorio-discord-rich-presence/releases) and
   extract it somewhere permanent. Make sure the binary is executable
   (`chmod +x factorio-discord-rp`).
2. Set up Steam. With Steam **closed**, run:
   ```
   ./factorio-discord-rp --apply
   ```
   It finds your Steam (`~/.local/share/Steam`, `~/.steam/steam`, or the Flatpak one),
   keeps a backup of `localconfig.vdf`, and puts this in Factorio's launch options,
   leaving anything you already had there:
   ```
   "/path/to/factorio-discord-rp" %command%
   ```
   Add `--close-steam --restart-steam` and the app closes Steam for you, makes the
   change, and opens it again. `--dry-run` shows what would change without touching
   anything, and `--setup` prints what was detected plus the line to paste by hand in
   Steam → Factorio → Properties → Launch Options (it also copies it to the clipboard if
   `wl-copy`, `xclip` or `xsel` is installed).

   If Steam is a Flatpak, see [Steam as a Flatpak](#steam-as-a-flatpak) below.
3. Install the «Discord Rich Presence» mod, same as above — from the
   [Mod Portal](https://mods.factorio.com/mod/discord-rich-presence) or from the
   game itself.
4. Play. The app launches Factorio, publishes while it stays open, and closes itself
   shortly after you close it. Check the card **from another Discord account**.

Optional: `./factorio-discord-rp --autostart on` starts the app with your desktop
session (an entry in `~/.config/autostart`) instead of with the game; `--autostart off`
removes it. There's no icon to quit it from, so use `pkill factorio-discord-rp`.

No Application ID setup is needed for normal use, same as on Windows. To stop using it,
run `./factorio-discord-rp --uninstall` (with Steam closed; it removes only its own part
of the launch options), `--autostart off` if you turned that on, and delete the binary.

`factorio-discord-rp --check` from a terminal reports what it can find (paths,
Application ID) without touching Discord; logs go to
`~/.local/share/factorio-discord-rp/factorio-discord-rp.log`.

### Steam as a Flatpak

Flatpak Steam runs in a sandbox that can't see the app or Discord by default, so two
permissions are needed (`--setup` and `--apply` print these with your real path):

```
flatpak override --user --filesystem=/path/to/the/folder:ro com.valvesoftware.Steam
flatpak override --user --filesystem=xdg-run/discord-ipc-0 com.valvesoftware.Steam
```

If Discord is a Flatpak too, use `--filesystem=xdg-run/app/com.discordapp.Discord` for
the second one. The first isn't needed if you keep the app inside
`~/.var/app/com.valvesoftware.Steam`. This part is the most experimental: it depends on
how the sandbox exposes Discord's socket, which may vary between setups.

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

When a mod release comes with a newer companion app, you get a chat message and a small
window with the download link when you join a game. Click "Done, I've updated it" to stop
it for that save until the next app release (the confirmation is stored in each save, so
you'll be asked once per save), or turn it off everywhere with the "Remind me to update
the companion app" setting.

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
