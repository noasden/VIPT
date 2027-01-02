# VIPT - Path Traced Global Illumination Mod

**ReSTIR, path guiding, light cache and Ray Reconstruction: path tracing integration for GTAVI**

[Download](https://github.com/noasden/VIPT/releases/latest) · [Install](#install) · [What's new](#whats-new-in-043) · [Compatibility](docs/COMPATIBILITY.md) · [Known issues](docs/KNOWN_ISSUES.md) · [Technical overview](docs/TECHNICAL.md) · [Report a problem](https://github.com/noasden/VIPT/issues)

VIPT replaces the lighting of the console version of the game, on PC, with path tracing: global illumination, sun and lamp shadows, reflections, glass and water are worked out with rays, then cleaned by NVIDIA Ray Reconstruction. It installs into the build you already play on.

> [!IMPORTANT]
> **The game is not included**, nor any of its files, nor any build. You need your own copy, already running. This is an independent, unofficial project: it is not made or supported by the authors of the builds, by the game's developer or publisher, or by NVIDIA. Please do not report its problems to them.

## Compatibility

| Build | Version it was tested with | Renderer |
|---|---|---|
| VODKA | **0.9.2** | its only one |
| vodka-continued | **1.1.5** | **Legacy** |
| Tequila | **1.1.0** | **Classic** |
| larp-more-better (LMB) | **0.9.1** | its only one |

**Native renderers are not supported.** vodka-continued starts new installs on Native: choose Legacy in its launcher, and leave its own path tracing (Experimental) off: the two do not run together. Tequila starts on Classic by itself.

**larp-more-better may show more problems than the others.** It is the only one of the four that does not come from VODKA, where VIPT began, and it works differently inside. If something looks wrong there, please say so: those reports help the most.

Other versions may work: the installer says so and asks before it goes on. What was tested on each build is in [Compatibility](docs/COMPATIBILITY.md).

**You need**

- Windows 10 or 11, and an **NVIDIA RTX** card with at least 8 GB of video memory. A recent driver is recommended.
- The game already running in one of the builds above.
- In the build's settings (F10): Upscaler = **DLSS**, Ray Reconstruction = **on**.

AMD and Intel cards, Linux and the Native renderers are not supported.

## Install

1. Download `VIPT-Mod-0.4.3.zip` from [Releases](https://github.com/noasden/VIPT/releases/latest) and extract it anywhere.
2. Close the game. Start **Install VIPT.cmd** and pick the folder of your build, the one with `vodka.exe`, `vodka-continued.exe`, `tequila.exe` or `larp.exe` in it. Or drop that folder on the script.
3. Start your build as you always do. Check DLSS and Ray Reconstruction in F10, then press F1.

One extraction does for several builds: do step 2 once for each. The build's own files, its settings, your saves and your other mods are not changed.

- **Update:** the same steps with the new zip. Your VIPT settings stay.
- **Remove:** close the game and do the same with **Remove VIPT.cmd**.
- **Coming from 0.3.x:** install into an original build, not into the old VIPT folder. The old version played on its own copy of your save: read [Coming from 0.3.x](docs/TROUBLESHOOTING.md#coming-from-03x) before you delete it.

## In game

| Key | |
|---|---|
| **F1** | VIPT menu: on and off, sun shadows, comparison, profile. It says why when path tracing cannot run |
| **F2** | Both pictures side by side |
| **F4** | Path tracing on or off |
| **F10** | The build's own settings: resolution, DLSS, Ray Reconstruction, frame generation |

| Profile | Paths per pixel | Bounces | Reach |
|---|---|---|---|
| Light | 1, every other pixel | 3 | 1200 m |
| **Normal** | 1 | 6 | 2000 m |
| High | 2 | 6 | 2500 m |
| Max | 4 | 8 | 3500 m |

Start with **Normal**, the one that was tested the most. VIPT changes none of the build's settings.

## What's new in 0.4.3

- **Much less flicker at night:** no more pale patches that come and go on walls, floors and piers, and light tubes that hold still.
- **No more steps of light and black squares** on awnings and cloth beside a lamp.
- **Distant trees in reflections are the real trees**, with their colours and the holes in their crowns, instead of plain green shapes.
- **Water at night shows the far shore again.**
- **Plants on walls** some way off are shaded like the rest, and no light comes through the walls of a car park any more.
- **About the same speed as 0.4.2.**

## New in 0.4.2

- **Crisp lamp shadows.** The game has a size of its own for the shadows of each lamp, and VIPT now uses it. Before, many shadows indoors were a blur.
- **Shadows where things touch:** small things such as tools and cups have theirs right at the table, without a line of light in between.
- **Faces** under lamps have the shadow of their own hair.
- **Car parks:** no more straight-edged dark blocks on walls and floors.
- **Light tubes:** the steps of 8 x 8 pixels on the walls beside them are gone, and metal shines along the whole tube.
- **Petals, white plastic and coloured panes** let light through in their own colour, without a leaf's green tint.
- **The same speed as 0.4.1.**

## New in 0.4.1

- **Works on vodka-continued 1.1.4 and later**, with its Legacy renderer (played on 1.1.5).
- **A new F1 menu**, which says at a glance whether path tracing runs and what to do when it does not, and a switch for the sun's **Path Traced Shadows**.
- **The sea, rivers and pools are in reflections**, lit signs have their own colours there, and nobody is bald in a mirror any more.
- **More shadows:** hedges, plants in pots, distant trees and power lines.
- **Fewer wasted rays:** 5 to 16 % off the mod's own time on the card, with the camera still, in the three places measured. Other fixes take part of it back.

## New in 0.4.0

- **A mod of its own.** No modified build and no launcher any more: VIPT goes into the build you already have, on four of them.
- **Path traced shadows.** The shadows of the sun and of the lamps are traced with rays instead of being blended with the game's own: sharp at contact, softer with distance, for small objects too. The game's shadow map only adds what the rays' scene lacks, above all leaves that move in the wind.
- **Steadier people.** Much less noise on skin and clothes, above all at night among many lamps.
- **Water at night** mirrors distant lamps, lit windows and trees.
- **Reflections** show the dirt, wear and rust of vehicles. Half-shiny floors no longer show patches.
- **Your settings stay yours.** Nothing in F10 is forced or locked, frame generation included.
- **Fixes:** halos around objects indoors, shadows cast by the underside of terrain, black areas in a car park on ultrawide screens, green stains on ceilings, light leaking through walls, a severe slowdown after changing DLSS mode.

Everything else is in the [changelog](CHANGELOG.md).

## Performance

Path tracing is heavy on every card. On an RTX 3060 Ti, 1440p, Normal profile, without frame generation, measured with 0.4.0:

- DLSS Quality: about 19 FPS in a street by day, about 12 in a neon street at night.
- DLSS Balanced: 17 to 18 FPS in a busy street by day, where the game alone holds 24 to 25.

DLSS Quality keeps finer shadows than Balanced. More figures, and what fits in how much video memory: [Performance](docs/PERFORMANCE.md).

## Known issues

There are still bugs. **All feedback and bug reports are welcome**, even for something small: open an [issue](https://github.com/noasden/VIPT/issues).

- Sunlight through a window can show grain, and some of its shadows can shift between two shapes.
- The shade of distant trees can be paler than in the original.
- Stickers and paint on walls are missing from reflections where they are not on screen too, and small distant plants are simpler there.
- Driving fast at night, squares of light or shade can show for a moment on the seats or on the road beside the car.
- The shade of power lines can look dashed, as in the original.
- Video memory is nearly full on 8 GB cards. The first start, and a change of DLSS mode, can freeze the picture for a moment.

The full list: [Known issues](docs/KNOWN_ISSUES.md).

## The code

All of the source code is in this repository: [`vipt`](vipt) is the mod (Rust and HLSL), [`vipt-early`](vipt-early) the small loader that two of the builds need. How it works and how to build it: [Technical overview](docs/TECHNICAL.md). To take part: [Contributing](CONTRIBUTING.md).

## Credits and license

- VIPT began inside VODKA 0.9.2, by skuza and its contributors, itself based on `larp`. Thanks to them, and to the authors of the other builds.
- Thanks to everyone who tested and reported, among them capybarych for detailed reports on shadows and reflections, and to tikD1337, who corrected metallic paint in the respray preview ([#9](https://github.com/noasden/VIPT/pull/9)) and saved work in the ray programs ([#12](https://github.com/noasden/VIPT/pull/12)). A community patch for 0.3.4 pointed at two of the fixes: light leaking through the light cache, and noise on people. They were written anew for the mod.
- DLSS and Ray Reconstruction are NVIDIA's, under NVIDIA's own license. They come with your build and are not in this repository.
- Published ideas it uses: ReSTIR GI (Ouyang and others, 2021), path guiding, and light kept in cells of space.

Released under the [GPL-3.0](LICENSE). Other names and trademarks belong to their owners.

### AI disclosure

The mod and most of these pages were written by Claude Opus 5.6 (Anthropic) through Claude Code, with reviews and analysis by Codex (OpenAI). The owner of this repository directed the work and tested it in game.
