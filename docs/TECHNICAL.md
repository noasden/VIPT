# Technical overview

[The idea](#the-idea) · [What happens in a frame](#what-happens-in-a-frame) · [Shadows](#shadows) · [How it stays fast enough](#how-it-stays-fast-enough) · [Materials](#materials) · [Where to find what](#where-to-find-what) · [Building it](#building-it)

## The idea

The builds all run the game's own GPU programs on Direct3D 12, each known by the hash of the program. VIPT is loaded into the build and watches its device, its pipelines and its command lists. Just before or after some of the game's programs it runs one of its own, with the same inputs still bound. So it finds the camera, the depth, the materials, the lamps, the sun and the sky where the game keeps them. The build gives the scene for the rays and Ray Reconstruction. Nothing is changed on the disk, and everything the path tracing keeps is in one buffer of its own.

Each build puts those inputs in registers of its own choosing. The map of them lies in the build's shader cache: VIPT reads it there, and gives its programs a root signature that puts everything where they look for it. larp-more-better finds its views by number instead, and has its own way in (`numbers.rs`). That is how one library does for all four builds.

It is a hybrid: what the eye sees first is still drawn by the game, and the final shading is the game's own, with VIPT's light in place of its probes, mirror rays and shadow masks. If something the light needs is not found, nothing is replaced. If only the way in for the reflections is not found, the game's own reflections stay, and F1 says so.

## What happens in a frame

| Step | Programs | What they do |
|---|---|---|
| 1. Collect | `begin` `sunInputs` `nightInputs` `records` `lamps*` `materials` `matter` | Note the camera, depth, normals, lamps, the sun, sky and clouds, and where the material records are |
| 2. Light cache | `cellsFind` `cellsAim` `cellsSettle` | Renew the memory of the light, kept in cells of space that grow with the distance |
| 3. Trace | `aim` `shoot` `shade` `shadeHeavy` `goOn` `settle` | Follow the paths. A path ends early on a cell whose light is known |
| 4. Sun | `sunTrace` `sunCompose` | The shadows of the sun |
| 5. Choose | `choose` `look` `mix` | Pick a lamp, and one path among those of the pixel, of the frames before and of its neighbours, check with a ray that nothing stands before them, add them up |
| 6. Glass and water | `glass*` `water*` | Rays for each pixel of glass or water |
| 7. Give back | `putLight` `lampsTaken` `fogLight` | Write the light where the game's own final shading reads it |
| 8. Denoise | `guides` | Give Ray Reconstruction the normals, colours, roughness and distances it needs to tell detail from noise |

## Shadows

A ray goes from each point to a random place on the disc of the sun, or on the lamp. A shadow is therefore sharp at contact and softens with distance by itself, and Ray Reconstruction makes a clean edge of the noise.

The scene the rays travel through has its trees standing still, and lacks some things: now and then a tree, hedges, plants in pots, power lines. The game's own shadow map has them, moving. So where a ray towards the sun found its way free, that map is asked as well (`sunCompose`). What it shows counts from 2 m away on, and fully from 4 m. Nearer, it counts for trees, and where the rays' scene has nothing at that place, so that nothing gets two shadows. For power lines, and far off where only the coarsest part of the map reaches, the game's finished shadow is taken.

## How it stays fast enough

- **Small compute shaders instead of one large one.** Tracing, colours and light are separate programs that hand their results on in memory. One long program took three times as long for the same rays.
- **Equal materials side by side.** A card runs 32 rays at a time, and all wait for the slowest. 256 rays are put in order by material before their colours are looked up, and long materials (cars, people, painted walls) have a program of their own.
- **Inline ray queries** (`RayQuery`, shader model 6.6) over the acceleration structures that the build already keeps for the game. Nothing is built twice.
- **Paths are shared** between neighbours and frames (ReSTIR GI). What a neighbour found counts by how likely this pixel was to find it, and one ray checks it.
- **Rays are guided.** Small tables learn from which directions light comes to a place. Most rays follow them, and each is weighed by its chance, so the light stays the same with less noise.
- **Lamps are remembered.** Each 8 x 8 square knows which lamps reach it, so few rays go to lamps behind a wall.

## Materials

A ray that lands somewhere has to know what is there. `rules.hlsli` says for each of the game's material programs how its colour is made (a picture and a tint, layers, painted walls, people, cars), and `colour.hlsli` does the same steps as the game: palettes, worn edges, dirt, car paint and stickers, cloth, moving signs and screens. `matter.hlsl` reads which way satin threads and brushed metal run, so that their reflections stretch the right way.

## Where to find what

| Path | What |
|---|---|
| [`vipt/src/hook.rs`](../vipt/src/hook.rs) [`watch.rs`](../vipt/src/watch.rs) [`list.rs`](../vipt/src/list.rs) [`part.rs`](../vipt/src/part.rs) | Stands between the build and Direct3D 12 |
| [`vipt/src/root.rs`](../vipt/src/root.rs) [`maps.rs`](../vipt/src/maps.rs) [`names.rs`](../vipt/src/names.rs) [`numbers.rs`](../vipt/src/numbers.rs) | What the registers of a pass hold in each build |
| [`vipt/src/ngx.rs`](../vipt/src/ngx.rs) [`guides.rs`](../vipt/src/guides.rs) | What Ray Reconstruction is told |
| [`vipt/src/full_pt.rs`](../vipt/src/full_pt.rs) | The buffer, the order of the programs, the settings |
| [`vipt/src/window.rs`](../vipt/src/window.rs) [`full_pt/menu.rs`](../vipt/src/full_pt/menu.rs) | The F1 menu and the profiles |
| [`full_pt/trace.hlsl`](../vipt/src/full_pt/trace.hlsl) | Rays, sun, sky, lamps, shadows |
| [`full_pt/path.hlsl`](../vipt/src/full_pt/path.hlsl) [`stages.hlsl`](../vipt/src/full_pt/stages.hlsl) | The steps of a path |
| [`full_pt/cache.hlsli`](../vipt/src/full_pt/cache.hlsli) [`hints.hlsli`](../vipt/src/full_pt/hints.hlsli) | The memory of the light, the guided rays |
| [`full_pt/colour.hlsli`](../vipt/src/full_pt/colour.hlsli) [`rules.hlsli`](../vipt/src/full_pt/rules.hlsli) [`matter.hlsl`](../vipt/src/full_pt/matter.hlsl) | Materials |
| [`full_pt/glass.hlsl`](../vipt/src/full_pt/glass.hlsl) [`pane.hlsl`](../vipt/src/full_pt/pane.hlsl) | Glass and water |
| [`full_pt/instead.hlsl`](../vipt/src/full_pt/instead.hlsl) | Giving the light back to the game |
| [`full_pt/shared.hlsli`](../vipt/src/full_pt/shared.hlsli) | What lies where in the buffer |
| [`vipt/pack`](../vipt/pack) [`vipt/tools`](../vipt/tools) | The installer, the tools that compile the shaders and package a version |
| [`vipt-early/src/lib.rs`](../vipt-early/src/lib.rs) | The early loader, `winmm.dll` |

The compiled shaders (`*.dxil`) lie next to their sources only so that `cargo build` works at once. There are three sizes of each: `full_pt/` for pictures of up to 2.1 million pixels before DLSS, `wide/` up to 3.1, `large/` up to 5.0. Those whose name ends in `N` are for larp-more-better.

## Building it

You need Rust 1.98.1 (`x86_64-pc-windows-msvc`), the C++ tools of Visual Studio and the Windows SDK (10.0.26100, for `dxc.exe` and `rc.exe`). No code of a build and no file of the game is needed.

```powershell
$env:DXC = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
cargo build --release --manifest-path vipt-early\Cargo.toml
cargo build --release --manifest-path vipt\Cargo.toml
```

`cargo test --release` in `vipt` needs neither the game nor a graphics card. After a change to a shader: `vipt\tools\shaders.ps1`.

This makes the two zips of a version, the player's and the source:

```powershell
vipt\tools\pack.ps1 -Vipt vipt\target\release\vipt.dll -Early vipt-early\target\release\winmm.dll -Out dist
```

What is not here, because it is not ours to give: the game and its files, the builds, and the libraries of NVIDIA and Microsoft.
