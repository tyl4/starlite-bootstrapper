# Starlite Bootstrapper

An alternative launcher for Roblox on Windows 10 and 11, built with Rust and Tauri 2.
Independent project, not affiliated with or endorsed by Roblox Corporation.

**Status: 0.3.0, early test build.**

| Works | Not built yet |
| --- | --- |
| Installing, updating, repairing and removing Roblox | Linux launching, through Sober |
| Opening Roblox, and handling website Play buttons | Code signing |
| Global and per-game graphics from Roblox's allowlist | |
| Power plan, apps, playtime and Discord status per session | |
| Performance options, game shortcuts, private servers, history, looks | |

Tested end to end on Linux against a stand-in for Roblox's servers. Windows-only parts
(links, power plan, graphics driver check) need testing on a Windows PC.

## Build on Windows

1. Install [Rust](https://rustup.rs) with the Visual Studio C++ build tools.
2. In `src-tauri`, run `cargo build --release`.
3. The app is `src-tauri/target/release/starlite.exe`.

Run the tests with `cargo test` in `src-tauri`.

## Layout

- `ui/sky.js`: star field, constellation, opening and closing animation
- `ui/app.js`: pages and launch sequence
- `src-tauri/src/roblox.rs`: downloading, checking and unpacking Roblox
- `src-tauri/src/launch.rs`: one launch from start to finish, and the session after it
- `src-tauri/src/links.rs`: website links, with backup and restore
- `src-tauri/src/discord.rs`: Discord status
- `src-tauri/src/system.rs`: process list, power plan, opening apps
- `src-tauri/src/flags.rs`: the allowlist
- `src-tauri/src/settings.rs`: saving, and setup codes

## Rules this project keeps

Starlite does not change Roblox's files or memory, run multiple instances, pin old
versions, block ads or telemetry, or read cookies or logs.

Graphics settings go in `ClientAppSettings.json`, the file Roblox reads for allowlisted settings.

Package layout and endpoints were checked against [Corestrap](https://github.com/selvoxel/corestrap) (MIT).

MIT licensed. The bundled Instrument Sans font is under the SIL Open Font License.
