# VIPT

Path tracing for GTA VI on PC, as a mod of its own: a library that the build loads from its `mods` folder. For players: the page of the repository, and `pack/README.txt`.

## Build

- Rust 1.98.1 (`x86_64-pc-windows-msvc`), the MSVC build tools, and the Windows SDK (10.0.26100) for `dxc.exe` and `rc.exe`.
- `set DXC=<path of dxc.exe>`, then `cargo build --release` in `vipt`, and the same in `vipt-early`.
- The passes in `src/full_pt` are kept compiled beside their text. After a change: `tools/shaders.ps1`.
- `cargo test --release` needs no game and no graphics card.
- `tools/pack.ps1 -Vipt <vipt.dll> -Early <winmm.dll> -Out <folder>` makes the player's zip and the source zip.

Nothing of a build is needed to compile it.

## What lies where

| | |
|---|---|
| `src/watch.rs`, `root.rs`, `host.rs` | stands between the build and the graphics card, finds the title's passes |
| `src/names.rs`, `maps.rs`, `registers.txt` | what the registers of a pass hold in each build, and how that is learned |
| `src/ngx.rs`, `guides.rs` | what Ray Reconstruction is told |
| `src/full_pt.rs`, `src/full_pt/` | the light itself |
| `src/window.rs` | the F1 menu |
| `pack/` | the player's installer and read-me |

GPL-3.0. It started inside VODKA (GPL-3.0).
