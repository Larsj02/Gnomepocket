# Gnome Pocket

Play your own games for the Nintendo DS and eight other consoles in a window in World of Warcraft. The game runs in an emulator on your PC, WoW only gets the picture.

**Read this first.** Blizzard has not approved this app. Their terms forbid programs that are "not expressly authorized", so you use it
at your own risk. It never touches the process of the game and never presses keys in it. Only play copies of games you own.

1. Install the app and start it. It finds your versions of WoW (Retail, Forever, all kinds of Classic) and puts the addon there. Each has a switch in the app
   and needs about 160 MB. The saved games are the same in all of them. Restart WoW once.
2. Choose the folder with your games, see the table below.
3. Type `/pocket` in the game, or click the button at the minimap. The free game Delve is already there. A right-click on the button shows the games of one console, and so does `/pocket gba`.

| Console | Files | Chat | Emulator |
|---|---|---|---|
| Nintendo DS | `.nds` | `ds` | [melonDS DS](https://github.com/JesseTG/melonds-ds) 1.4.0, GPL-3.0 |
| Game Boy, Game Boy Color, Game Boy Advance | `.gb` `.gbc` `.gba` | `gb` `gbc` `gba` | [mGBA](https://github.com/libretro/mgba/tree/0756cfb071bf1031b60777cfa02efa360a015c32), MPL-2.0 |
| Game Gear, Master System | `.gg` `.sms` | `gg` `sms` | [Gearsystem](https://github.com/drhelius/Gearsystem/tree/c7053efaeaa5194eabb02404ff03d4c109a2bfd1), GPL-3.0, [without its FM chip](scripts/gearsystem) |
| NES | `.nes` | `nes` | [Mesen](https://github.com/libretro/Mesen/tree/db07fcfce6), GPL-3.0 |
| Mega Drive | `.md` `.gen` | `md` | [BlastEm](https://github.com/libretro/blastem/tree/efdf9c9018), GPL-3.0 |
| PC Engine, only cards, experimental: not tested with a full game yet | `.pce` | `pce` | [Geargrafx](https://github.com/drhelius/Geargrafx/tree/cf270bb), GPL-3.0 |

On the DS the mouse is the pen. W A S D are the direction buttons, L and K are A and B, I and J are X and Y, Q and E are the shoulder buttons,
Enter is Start, Backspace is Select. On the Mega Drive J, K and L are A, B and C, and Q, I and E are X, Y and Z. All keys can be changed under Menu, Keys. Esc gives the keyboard back to WoW. When a fight starts, the device puts itself away and the game waits.

With HDR or a color filter of Windows the app can't read the signal of the addon, so turn them off.

You need no system files of a real console. Copies of DS games must be decrypted, most tools do that. Some DS games don't work without the original system files.

The menu of the device has the color of the case, the size, and two switches that are off at first: Flight Mode opens the window when you take
a flight path, and the other one pauses the game after landing.

Before you uninstall the app, turn off all versions of WoW in it. That removes the addon and its data from the game.

## Parts

| Folder | What |
|---|---|
| `emulator` | The program that runs one game: loads the core, keeps the time, plays the sound, saves |
| `core` | The app without its window: list of games, settings, connection to WoW |
| `desktop` | The window, made with Tauri |
| `addon` | The addon. The app contains it and puts it into the game. |
| `art` | The look of the device and the sign. `tools/art.py` makes all pictures, icons and fonts from it. |
| `site`, `functions/releases` | The homepage, and the function that tells the app and the homepage which version is newest |

The connection to WoW is [GnomeLink](https://github.com/Larsj02/GnomeLink). The emulators are libretro cores, all unchanged but Gearsystem.

## Build

Clone [GnomeLink](https://github.com/Larsj02/GnomeLink) (tag `v0.2.0`) next to this folder. `scripts/core.ps1` loads the emulators and Delve. Then `npm install` and `npx tauri build` in `desktop`.

Tests: `cargo build -p pocket-emulator`, then `cargo test`. Some play free games from `roms/`, which are not part of this repository:
`Traffic_Escape_DS.nds`, `delve-v2.5.1.nds`, [`libbet.gb`](https://github.com/pinobatch/libbet), [`ucity.gbc`](https://github.com/AntonioND/ucity), [`240p.gba`](https://github.com/pinobatch/240p-test-mini),
[`waternet.gg`](https://github.com/joyrider3774/waternet), [`gridrider.sms`](https://github.com/DanielMerchan/sms-gridrider), [`thwaite.nes`](https://github.com/pinobatch/thwaite-nes) and [`breakout.md`](https://github.com/monteslu/retro-homebrew-games). Without them these tests are skipped.

## Release

Change the version in `Cargo.toml` and `addon/GnomeDS/GnomeDS.toc`, commit, then `python tools/release.py`. It tests, builds and signs, and asks before
it uploads. The app only installs updates with a signature of the key in `~/.gnomepocket`. Keep a copy of it: without it nobody can be updated.

## License

GPL-3.0-or-later. [Delve](https://github.com/pandymic/delve-nds) by Michal Pandyra is under the MIT license, the font Archivo under the OFL. Not affiliated with Blizzard Entertainment, Nintendo, Sega or NEC.
