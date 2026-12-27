<p align="center">
  <img src="docs/banner.svg" alt="Starlite, a launcher for Roblox on Windows 10 and 11" width="100%">
</p>

<p align="center">
  <a href="https://github.com/tyl4/starlite-bootstrapper/releases/latest"><img src="docs/download.svg" alt="Download Starlite" height="50"></a>
</p>

<p align="center">
  Version 0.3.0 for Windows 10 and 11. Free and open source.
</p>

Starlite installs Roblox, keeps it up to date and gives each game its own graphics. While it works, every package Roblox downloads becomes a star. When the last one checks out, the constellation is complete and your game opens.

<p align="center">
  <img src="docs/launch.png" alt="Starlite installing Roblox: stars light up and join into a constellation, with progress below" width="86%">
</p>

## What you can do with it

**Set graphics for each game.** Choose the renderer, textures, edge smoothing and more, or start from a preset. Starlite uses only the settings Roblox allows, and shows you which imported flags Roblox would ignore.

**Get into games faster.** Save games and private servers, then open them from Starlite or a desktop shortcut. Play buttons on roblox.com can open Starlite too, if you turn that on.

**Tune Windows for play.** Pick the graphics card, process priority and power plan. Your own power plan comes back when you stop playing.

**See your playtime.** A 14-day chart and time per game, stored only on your PC.

**Make the sky yours.** Four constellations and five star colors, with quick and reduced motion settings.

<table>
  <tr>
    <td width="50%"><img src="docs/graphics.png" alt="Graphics page with presets and settings for each game"></td>
    <td width="50%"><img src="docs/look.png" alt="Look page with star colors and the fox constellation"></td>
  </tr>
  <tr>
    <td>Graphics, for every game or just one</td>
    <td>The fox constellation in rose</td>
  </tr>
</table>

<p align="center">
  <img src="docs/history.png" alt="History page with a playtime chart, showing sample data" width="70%"><br>
  Playtime history, shown with sample data
</p>

## Is it safe?

- Every Roblox file comes from Roblox's own servers and is checked against its checksum before it's installed.
- Starlite doesn't change Roblox's program files or memory, run multiple instances, hold back updates, block ads or telemetry, or read cookies or logs.
- No third-party launcher is guaranteed safe to use, and Roblox can change its rules at any time.
- This is an early build. Desktop shortcuts and the Performance options are new and lightly tested.

Found a problem? [Open an issue](https://github.com/tyl4/starlite-bootstrapper/issues) and include `%APPDATA%\app.starlite.bootstrapper\starlite.log`.

<details>
<summary><b>Build it yourself</b></summary>

<br>

Starlite is written in Rust with Tauri 2, and plain HTML, CSS and JavaScript.

1. Install [Rust](https://rustup.rs) with the Visual Studio C++ build tools.
2. In `src-tauri`, run `cargo build --release`.
3. The app is `src-tauri/target/release/starlite.exe`.

Run the tests with `cargo test` in `src-tauri`.

| File | What it does |
| --- | --- |
| `ui/sky.js` | Star field, constellations, opening and closing animation |
| `ui/app.js` | Pages and the launch sequence |
| `src-tauri/src/roblox.rs` | Downloading, checking and unpacking Roblox |
| `src-tauri/src/launch.rs` | One launch from start to finish, and the session after it |
| `src-tauri/src/links.rs` | Website links, with backup and restore |
| `src-tauri/src/system.rs` | Process list, power plan, shortcuts, Windows options |
| `src-tauri/src/flags.rs` | The list of graphics flags Roblox allows |
| `src-tauri/src/settings.rs` | Saving, and setup codes |
| `src-tauri/src/discord.rs` | Discord status |
| `tools/art.py` | Draws the artwork on this page |

</details>

## Credits and license

[MIT licensed](LICENSE). The Instrument Sans font is under the [SIL Open Font License](ui/fonts/OFL.txt). Package layout and endpoints were checked against [Corestrap](https://github.com/selvoxel/corestrap), also MIT.

Starlite is an independent project, not affiliated with or endorsed by Roblox Corporation.
