# Known issues in 0.4.0

Bugs remain, and this list is surely not complete. All feedback and bug reports are welcome: open an [issue](https://github.com/noasden/VIPT/issues), [here is what helps](TROUBLESHOOTING.md#reporting-a-problem).

## Light and shadows

- **Sun through a window or a glass door:** grain, and shadows that can shift between two shapes.
- **Distant trees:** the shade of broadleaf trees is paler than in the original. A palm can be missing from the scene the rays travel through: its shadow is then taken from the game, but it lacks in reflections and bounced light.
- **Plants on distant facades** are too bright, too flat, and lack part of their shadow on the wall.
- **Fine shadows** depend on the resolution before DLSS: softer with Balanced than with Quality.
- **Noise** can remain with a low sun, among many coloured lights, in smoke, and for a moment after a fast turn of the camera.
- **Bounced light** takes a few seconds to settle in a place just discovered.

## Reflections and materials

- **Lamps on distant water** can flicker as small dots at night.
- **Glowing statues in the bay:** white squares, dark spots, and almost no reflection in the water.
- **Distant sea** is darker than in the original under a grey sky. Some puddles are too bright in a storm.
- **Distant trees** look round in reflections. Plants reflected in large waters need more testing.
- **Vehicles in reflections** lack some decals. Matte paint, chrome and wheels are approximate. Road signs can lack their letters.
- **Tinted glass** can be slightly off in colour. What lies behind a window can be almost missing from its reflection on an awning.

## Performance and compatibility

- High cost on every card, and video memory nearly full with 8 GB. With too little of it for the DLSS mode chosen, the game keeps its own light and F1 says so.
- The first start with a build or a new version takes longer. Changing the DLSS mode while playing can freeze the picture for 1 to 2 seconds.
- While the F1 menu is open, the game still gets the controller.
- Ray Reconstruction: rare failures were reported with 0.3.x and could not be reproduced.
- larp-more-better may show more problems than the other builds: it is the only one that does not come from VODKA.
- What differs between builds: [Compatibility](COMPATIBILITY.md).

Still the game's own, not path traced: vehicle lights, smoke, hair, clouds, the haze (with some of VIPT's light added), and the far distance.

## Reported on 0.3.4

These stay open until they are confirmed on the scene they were reported from.

| Report | In 0.4.0 |
|---|---|
| [#3](https://github.com/noasden/VIPT/issues/3) Halos around objects lit by lamps, indoors | Corrected, checked on a test scene |
| [#4](https://github.com/noasden/VIPT/issues/4) Tree shadows that stand still and lie over the game's | Redone, checked in game: one shadow, which moves with the wind |
| [#5](https://github.com/noasden/VIPT/issues/5) Shadows broken on mud | Corrected, checked in game on gravel and mud, not at the place of the report |
| [#6](https://github.com/noasden/VIPT/issues/6) Shadows of small objects that vanish one step away | Corrected, checked in game on other objects |
