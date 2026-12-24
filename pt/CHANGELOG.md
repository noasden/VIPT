# Path tracing: what changed

The version is that of the path tracing. The VODKA it is made on is given with it.

## 0.3.3

VODKA 0.9.2.

- **Coloured spots that came and went at night.** Each vehicle that passed made the whole picture forget the light it had gathered, several times a second in a busy street. Its lamps no longer count for that. In the game, on still grass beside a road: 23 times fewer flickering squares.
- **Windows and water at night have their colours again.** When the game was started at night, everything glass and water mirrored was grey: the list of materials was the one noted by the sun's pass, which does not run at night.
- **Max is faster in DLAA**: 12 to 13 % less time per frame on the test scenes, at 2560x1440 on an RTX 3060 Ti. No pixel gets more rays than it had at 1440p Quality, where that was already the bound. The picture is 0 to 4 % further from the reference than without that bound, about where High is. The standard program and the other profiles are as they were.
- **High and Max trace the paths they promise.** At 1440p Quality there is no room for two or four paths in every pixel, and what was left was rounded down: both traced as many rays as each other. Now what fits is shared between the pixels, others in each frame. Max also takes three lamps a pixel instead of two. On the test scenes Max costs 1.6 to 4 ms more a frame on an RTX 3060 Ti.
- **Dark patches after a change of picture**: when more rays were asked for than fit, the pixels left out learned that no light comes there, and High and Max stayed less exact than Normal for seconds. They now wait for their turn and keep what they knew.
- **A Path tracing tab in F10**, the last one, with what F1 offers: on and off, side by side, profile, picture, restart, what is running. It works with a controller. F1 stays as it was. A run without path tracing has VODKA's own tabs only.
- **Both menus say what becomes of VODKA's settings**: which are forced on, switched off, replaced or better kept off. The tab gives each one's reason and your own value, and those rows carry a "Path tracing" mark in the other tabs of F10.
- The tab says "High VRAM and RAM usage" when DLAA is chosen.
- A little less flicker near lights that few rays find.
- Four more materials (varnished objects, a worn fabric, furry ground) and the boards of road signs have their own colours in reflections. The letters of road signs are still missing there.

## 0.3.0

VODKA 0.9.2. The first version published with its source repository.

- **F1 opens the menu.** It never did when another window had been in front of the game since the start, and the launcher's own window always had been. F1, F2 and F3 no longer reach the game, and F2 and F3 only count with the game in front.
- The programs are now compiled with the optimisations of VODKA's own releases (AVX2, link-time optimisation). Not measured in the game yet.
- The files of NVIDIA, Microsoft and SDL are no longer in the zip. The launcher takes them from the VODKA already installed, or downloads them from their makers with VODKA's own script, which checks them.
- The path tracing no longer stops without a word after 64 rebuilt pipelines in one session.
- For those who tune it: `least` (the softness of the shadows of very small lamps) works again. It had been stuck at 0.004 since version 28, which is now its default: the picture is the same. The shaders are compiled with warnings as errors, so that such a slip cannot hide again.

## 0.2.9

VODKA 0.9.2.

- **Screens and lit ads in reflections**: a mirror, a glossy floor or a window showed the whole sheet of ads, small and repeated, instead of the ad the screen shows. The light those screens throw has the right colours too.
- 81 other materials with moving or shifted pictures, and objects that stand in series, follow the same rule.

## 0.2.8

VODKA 0.9.2.

- **F1 menu**: state, FPS, video memory, keys, profiles, and a restart in another DLSS mode.
- **Squares of noise that flicker under many coloured lights**: each part of the picture remembers which lamps reach it. About a third less flicker on the test scene made for it.
- **Undersides of boats and piers**: the moving light of the waves is back, without random rays.
- **Foam** is lit as foam, no longer as clear water.
- Less grain: flat areas are no longer sharpened, and sharpening starts lower.
- About 1 to 2 ms less for our light in the test interiors.
- The path tracing pauses, and says why, when the upscaler is not DLSS.

## 29 and before

VODKA 0.9.0 and 0.9.1. Not published. Path traced water, materials that follow the game's own rules, vehicles in reflections, guided rays, a memory of the light kept in the scenery, and the first path tracer.
