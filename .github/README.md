# VIPT

**ReSTIR, path guiding, light cache and Ray Reconstruction: path tracing integration for GTAVI**

[What you need](#what-you-need) · [Install](#install) · [In game](#in-game) · [What it does](#what-it-does) · [Known issues](#known-issues) · [The code](#the-code) · [Credits and license](#credits-and-license)

Path traced lighting for the console version of the game, on PC. An unofficial version of VODKA in which the sun, the sky, the lamps, bounced light, reflections, glass and water are all worked out with rays, then cleaned by NVIDIA Ray Reconstruction.

> [!IMPORTANT]
> **The game is not included**, nor any of its files. You need your own copy, already running with VODKA 0.9.2 or 0.9.1. This project is not made or supported by VODKA's authors, by the game's developer or publisher, or by NVIDIA. Please do not report its problems to them.

## What you need

- An **NVIDIA RTX** card with 8 GB or more. Driver 580 or newer is recommended.
- Windows 10 or 11, and the game running with VODKA 0.9.2 or 0.9.1.
- About 1 GB of free space.

**It is heavy.** On an RTX 3060 Ti at 1440p DLSS Quality it ran at 11 to 18 FPS depending on the place, where the original holds 30. On an RTX 5080 at 1440p DLAA, about 22 FPS. Both were measured with earlier versions. Lighter profiles and DLSS modes help. AMD and Intel cards cannot run it: it depends on Ray Reconstruction.

## Install

1. Download `VODKA-PathTracing-0.3.0.zip` from this repository's **Releases** and extract it into a normal folder, not the game's nor VODKA's.
2. Save your game and close VODKA.
3. Double-click `Play.cmd` and press Enter to accept the recommended answers.

It finds your game, save, compiled shaders and key bindings by itself. It plays on a **copy** of your save, in its own folder: your VODKA, its settings and your save are never changed. To remove it, delete its folder.

A few files belong to NVIDIA, Microsoft and SDL and are not in the zip. The launcher copies them from your VODKA, or offers to download the missing ones from their makers.

With an AI assistant such as Claude Code or Codex, open the folder and say: *"Read FOR-YOUR-AI-ASSISTANT.md and install this for me."*

## In game

| Key | |
|---|---|
| **F1** | Path tracing menu: state, FPS, video memory, profiles, and a restart in another DLSS mode |
| **F2** | Split screen: the original on the left, path tracing on the right |
| **F3** | Path tracing on or off |
| **F10** | VODKA's own settings |

Four profiles, changed at once in F1. **Normal** is the one that was tested the most.

| Profile | Paths asked per pixel | Bounces | Reach |
|---|---|---|---|
| Light | 1, every other pixel | 3 | 1200 m |
| **Normal** | 1 | 6 | 2000 m |
| High | 2 | 6 | 2500 m |
| Max | 4 | 8 | 3500 m |

Starting `vodka.exe` without `Play.cmd` gives plain VODKA: path tracing is off and F1 does nothing.

## What it does

- **Light** from the sun, the sky, the lamps and lit signs, up to 8 bounces, with a memory of the light kept in the scenery and paths reused between pixels and frames (ReSTIR).
- **Shadows** of the sun and the lamps, through leaves and on characters too.
- **Reflections** with the real materials: car paint, patterns, curtains, brushed metal, screens.
- **Glass and water**: windows, sea, rivers and pools, sun shadows in the water.

Still the game's own: vehicle lights, smoke, hair, clouds, the haze (with some of our light added), and the far distance.

## Known issues

Something else? Tell us in the **Issues** tab at the top of this page, with the place, the time of day and the weather.

### Light and noise

- **A slight flicker can remain in the dark**: corners of rooms, dusk, night, and where many coloured lamps meet, like a street corner with several bars. Less than before since 0.2.8.
- **Small squares of coloured noise** can still flicker on pale walls under many coloured lamps. Much fewer since 0.2.8.
- **Noise on clothes**, on the shaded side.
- **Noise and blur in smoke** where many lights change, as in a night club.
- **At night, a character seen from behind** can be very dark.

### Surfaces and reflections

- **Facades far away** are a little smoother than in the original.
- **Tinted windows** are not always the exact colour.
- **White marble** mirrors lanterns too little.
- **Vehicles in reflections** do not show their dirt, nor every sticker.

### Water and shadows

- **Waves** do not cast shadows on each other.
- **By the hotel pool**, by day, a large square shadow covers part of the terrace: the rays meet an invisible plate of the far scenery.

### Speed and stability

- **It is heavy**, on every card. With 8 GB of video memory, the first load can freeze for up to half a minute.
- **Ray Reconstruction "sometimes breaks"**, says one tester. Not reproduced yet: a `game.err` of it would help a lot.
- **Frame generation and mods** were never tested with it. The launcher turns them off.

### To be confirmed

Changed, but not yet checked well enough in the game:

- **Around boats and piers**: the flicker seems to be gone (0.2.8).
- **Screens and lit ads in reflections** show the right ad instead of a whole sheet of small ones (0.2.9).
- **Rain and haze at night** were hardly tested.

### Fixed

- **F1 did not open the menu** (0.2.9 and before). Fixed in 0.3.0, and seen working in the game.

### What testers say

| Version | Card and picture | |
|---|---|---|
| 0.2.8 | RTX 5080, 1440p DLAA | Much steadier FPS, even when driving fast. Still a little flicker on some things, but less than before. Fewer flickering squares of colour. The flicker around boats seems to be gone, not verified |

## The code

**All of the source code is in this repository**: the engine in Rust, the shaders in HLSL, the F1 menu, the launcher, the checks and the scripts that build and package it, on top of the complete source of VODKA 0.9.2, which is the first commit. The zip in Releases holds the same source once more, in `source\`. The compiled shaders (`*.dxil`) that lie next to their sources are only there so that `cargo build` works at once: `pt\shaders.ps1` makes them again from the sources.

What is not here, because it is not ours to give: the game and its files, and the libraries of NVIDIA, Microsoft and SDL.

### The idea

VODKA already runs the game's own GPU programs on Direct3D 12, and knows each of them by a hash. The path tracing stands beside those programs. Just before or after some of them it runs a program of its own, with the same inputs still bound. So it finds the camera, the depth, the materials, the lamps, the sun and the sky where the game keeps them, without changing the game.

In `crates/larp-gpu/src/draw.rs`, around every compute dispatch of the game (shortened):

```rust
if crate::full_pt::before(list, p, || self.view_shifts(list)) { /* set the game's state again */ }
match p.group_base {
    _ if crate::full_pt::skips(p) => (),              // ours stands in its place
    _ => unsafe { list.list.Dispatch(x, y, z) },      // the game's own work
}
if crate::full_pt::after(list, p) { self.host_compute_lost(); }
```

`before` and `after` look the hash up and do nothing for all other programs. Everything the path tracing keeps is in one buffer of its own.

### What happens in a frame

| Step | Programs | What they do |
|---|---|---|
| 1. Collect | `gather` `sun` `night` `scene` `lamps` `materials` `matter` | Note the camera, depth, normals, up to 256 lamps, the sun, sky and clouds, and where the material records are |
| 2. Remember | `hints` `cellsFind` `cellsAim` `cellsSettle` | Renew the memory of the light: 524,288 cells of space, from 12.5 cm near the camera to larger ones far away. In the Normal profile, 49,000 of them get new light each frame |
| 3. Trace | `aim` `shoot` `shade` `leafSun` `goOn` `settle` | Follow the paths. A path ends early on a cell whose light is known |
| 4. Choose | `choose` `look` `mix` | Pick a lamp, and one path among those of the pixel, of the frames before and of its neighbours, check with a ray that nothing stands before them, add them up |
| 5. Calm | `evenFind` `even` | Even out what flickers from one 8 x 8 square to the next |
| 6. Glass and water | `glass*` `water*` | A ray for each pixel of glass or water; the sun's shadows in the water and what lies under it |
| 7. Give back | `putLight` `putGleam` `putWaves` `lampsTaken` `fogLight` | Write the light where the game's own final shading reads it. Its light probes and mirror rays are skipped |
| 8. Clean | `rr/convert.rs` | Give Ray Reconstruction the normals, colours, roughness and distances it needs to tell detail from noise |

### How it stays fast enough

- **Small programs instead of one large one.** Tracing, colours and light are separate programs that hand their results on in memory. One long program took three times as long for the same rays.
- **Inline ray queries** (`RayQuery`, shader model 6.6) over the acceleration structures VODKA already keeps for the game. Nothing is built twice.
- **Paths are shared** between neighbours and frames (ReSTIR GI). What a neighbour found counts by how likely this pixel was to find it, and one ray checks it.
- **Rays are guided.** 16,384 small tables learn from which of 64 directions light comes to a place. Seven rays in ten follow them, and each is weighed by its chance, so the light stays the same with less noise.
- **Lamps are remembered.** Each 8 x 8 square knows which 16 lamps reach it, so few rays go to lamps behind a wall.

This is the loop that follows a light path (`path.hlsl`, shortened):

```hlsl
for (uint b = 0; b < bounces; b++)
{
    h = beyond(o, d, start, reach);                          // the next surface, through holes in leaves and fences
    if (h.kind == 0u) { light += through * skyLight(d); break; }
    bool ends = meet(h, d, b, spread, through, light, behind); // its colour, its glow, the light the cache knows there
    if (ends) break;
    if (!onward(h, b, spread, through, light, o, d)) break;    // sun and lamps on it, then the next direction
}
```

### Materials

A ray that lands somewhere has to know what is there. `rules.hlsli` says for each of the game's material programs how its colour is made (a picture and a tint, layers, painted walls, people, cars), and `colour.hlsli` does the same steps as the game: palettes, worn edges, car paint and stickers, cloth, moving signs and screens. `matter.hlsl` reads which way satin threads and brushed metal run, so that their reflections stretch the right way.

### Where to find what

| Path | Lines | What |
|---|---|---|
| [`crates/larp-gpu/src/full_pt.rs`](../crates/larp-gpu/src/full_pt.rs) | 1,650 | The hooks, the buffer, the order of the programs, the settings |
| [`full_pt/trace.hlsl`](../crates/larp-gpu/src/full_pt/trace.hlsl) | 1,230 | Rays, sun, sky, lamps |
| [`full_pt/path.hlsl`](../crates/larp-gpu/src/full_pt/path.hlsl) | 1,090 | What a path does where it lands, how light is weighed, haze |
| [`full_pt/stages.hlsl`](../crates/larp-gpu/src/full_pt/stages.hlsl) | 1,440 | The steps 2 to 5 above |
| [`full_pt/cache.hlsli`](../crates/larp-gpu/src/full_pt/cache.hlsli), [`hints.hlsli`](../crates/larp-gpu/src/full_pt/hints.hlsli) | 250 | The memory of the light, the guided rays |
| [`full_pt/colour.hlsli`](../crates/larp-gpu/src/full_pt/colour.hlsli), [`rules.hlsli`](../crates/larp-gpu/src/full_pt/rules.hlsli), [`matter.hlsl`](../crates/larp-gpu/src/full_pt/matter.hlsl) | 750 | Materials |
| [`full_pt/glass.hlsl`](../crates/larp-gpu/src/full_pt/glass.hlsl), [`pane.hlsl`](../crates/larp-gpu/src/full_pt/pane.hlsl) | 590 | Glass and water |
| [`full_pt/instead.hlsl`](../crates/larp-gpu/src/full_pt/instead.hlsl) | 480 | Giving the light back to the game |
| [`full_pt/shared.hlsli`](../crates/larp-gpu/src/full_pt/shared.hlsli) | 310 | What lies where in the buffer |
| [`larp-overlay/src/pathtracing.rs`](../crates/larp-overlay/src/pathtracing.rs), [`larp-hle/src/settings/menu/pathtracing.rs`](../crates/larp-hle/src/settings/menu/pathtracing.rs) | 720 | The F1 menu: how it looks, what it does |
| [`pt/`](../pt) | 980 | Build, checks, package, launcher and its tests |

The rest of VODKA is as its authors wrote it, but for some 430 lines in 16 files, most of them in `rr/convert.rs`. Everything that was changed or added: `git diff base-0.9.2`.

[`pt/README.md`](../pt/README.md) goes further: every hook with its hash, the layout of the buffer, how to add a program, build, test, package, and move to a new VODKA. What changed in each version is in [`pt/CHANGELOG.md`](../pt/CHANGELOG.md).

### Building it

Needs Rust, the C++ tools of Visual Studio and the Windows SDK:

```powershell
pt\build.ps1
```

VODKA's own documentation is in [`README.md`](../README.md).

## Credits and license

- VODKA 0.9.2, by skuza and its contributors, itself based on `larp`. Nearly everything here is their work: the path tracing is one part added to it, in December 2026.
- DLSS and Ray Reconstruction are NVIDIA's, under NVIDIA's own license. They are not in this repository.
- The path tracing uses published ideas: ReSTIR GI (Ouyang and others, 2021), path guiding, and light kept in cells of space.

Released under the [GPL-3.0](../LICENSE), like VODKA. Other names and trademarks belong to their owners.

### AI disclosure

The path tracing, its launcher and these pages were written by Claude Opus 5.6 (Anthropic) through Claude Code. The owner of this repository directed the work and judged it in game.
