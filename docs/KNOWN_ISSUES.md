# Known issues in 0.4.3

Bugs remain, and this list is surely not complete. All feedback and bug reports are welcome: open an [issue](https://github.com/noasden/VIPT/issues), [here is what helps](TROUBLESHOOTING.md#reporting-a-problem).

## Light and shadows

- **Sun through a window or a glass door:** grain, and shadows that can shift between two shapes.
- **Distant trees:** the shade of broadleaf trees can still be paler than in the original. A palm can be missing from the scene the rays travel through: its shadow is then taken from the game, but it lacks in reflections and bounced light.
- **Driving fast at night:** now and then, for a moment, squares of light or shade on the seats of your car, or on the road at the edge of its shadow.
- **The glowing bears on the bay** can show paler patches with sharp edges. New in 0.4.3.
- **High and Max, in closed places full of glowing things:** the light could go wrong, up to a red or white picture. Not seen here, but possible. If it happens, use Normal.
- **Fine shadows** depend on the resolution before DLSS: softer with Balanced than with Quality.
- **Noise** can remain with a low sun, among many coloured lights, in smoke, and for a moment after a fast turn of the camera, above all a half-turn.
- **Bounced light** takes a few seconds to settle in a place just discovered.
- **Power lines:** their shade comes from the game's own shadow map. It can look dashed, as in the original. Checked on VODKA only.
- **Glass or a blind right beside a lamp** can keep small steps of light.

## Reflections and materials

- **Stickers, paint and decals** that the game draws over walls and vehicles are in reflections only where they are on screen too. Elsewhere they are missing, and road signs can lack their letters.
- **Some neon tubes** are not in that scene either: a floor can show a plain panel where a neon sign glows. A sign that blinks can shine steadily in reflections.
- **Small distant plants** are simpler in water and mirrors than outside. The windows of very distant buildings are paler in water. A dark glass facade can lack the reflection of a building that the original shows.
- **Lamps on distant water** can still flicker as small dots at night. In the last tests there were fewer of them than with the game's own water.
- **Distant sea** is darker than in the original under a grey sky. Some puddles and wet lawns are too bright in a storm.
- **Vehicles in reflections:** matte paint, chrome and wheels are approximate.
- **Round things in sharp reflections** can look faceted.
- **Cars at night:** thin reflections of neon tubes can come and go on the sills and the corners of the bumper.
- **Hair in reflections** takes its colour from the picture on screen. Where the head itself is not in the picture, it is dark brown.
- **Pressed against a satin wall,** the picture shows a grain that is not there. It comes from Ray Reconstruction.
- **Tinted glass** can be slightly off in colour. What lies behind a window can be almost missing from its reflection on an awning.

## Performance and compatibility

- High cost on every card, and video memory nearly full with 8 GB. With too little of it for the DLSS mode chosen, the game keeps its own light and F1 says so.
- **Native renderers** (vodka-continued 1.1.4 and later, Tequila 1.0.0 and later) are not supported: choose Legacy or Classic. VIPT does not start there, and F1 can stay closed.
- vodka-continued 1.1.4 and later have path tracing of their own (Experimental, off by default). The two do not run together: leave it off, or VIPT stays off.
- A build started with `LARP_LEAN_SHADERS` or `LARP_PROMOTE_BINDINGS=0` can keep path tracing off. F1 names the switch.
- The first start with a build or a new version takes longer. Changing the DLSS mode while playing can freeze the picture for 1 to 2 seconds.
- With Compare (F2), the half with the game's own light can look noisier than the game alone. F4 shows the game as it is.
- The F1 menu keeps the controller to itself since 0.4.3. This was not tried with a real one.
- Ray Reconstruction: rare failures were reported with 0.3.x and could not be reproduced.
- larp-more-better may show more problems than the other builds: it is the only one that does not come from VODKA.
- What differs between builds: [Compatibility](COMPATIBILITY.md).

Still the game's own, not path traced: vehicle lights, smoke, hair, clouds, the haze (with some of VIPT's light added), and the far distance.

## Open reports

These stay open until they are confirmed on the scene they were reported from.

| Report | In 0.4.3 |
|---|---|
| [#3](https://github.com/noasden/VIPT/issues/3) Reflections that drift on glossy surfaces (Tequila) | Corrected in 0.4.1, checked in game on Tequila |
| [#3](https://github.com/noasden/VIPT/issues/3) Distant trees without shading (Tequila) | Corrected in 0.4.1, checked in game on Tequila |
| [#3](https://github.com/noasden/VIPT/issues/3) Halos and blocky contact shadows under lamps, indoors | Blocks corrected in 0.4.2, checked in the car park of the report, not at the shop wall of the first video |
| [#3](https://github.com/noasden/VIPT/issues/3) Shadows that change when the game swaps a tree or a bin for a simpler one | Corrected in 0.4.3 for the shadows seen here, not checked at the place of the report |
| [#3](https://github.com/noasden/VIPT/issues/3) A palm's shadow that depends on the camera angle | Not seen here |
| [#4](https://github.com/noasden/VIPT/issues/4) Tree shadows that stand still and lie over the game's | Redone in 0.4.0: one shadow, which moves with the wind |
| [#5](https://github.com/noasden/VIPT/issues/5) Shadows broken on mud | Corrected in 0.4.0, checked on gravel and mud, not at the place of the report |
| [#6](https://github.com/noasden/VIPT/issues/6) Shadows of small objects that vanish one step away | Corrected in 0.4.0, confirmed by the reporter |
| [#8](https://github.com/noasden/VIPT/issues/8) F1 asks for DLSS although it is on (vodka-continued) | F1 now names what keeps path tracing off. Works on 1.1.5 with the Legacy renderer |
| [#10](https://github.com/noasden/VIPT/issues/10) Bald in the mirror, some shadows missing | Hair corrected in 0.4.1. Shadows of small things indoors corrected in 0.4.2, but the place of the report was not found, so it was not checked there |
| [#13](https://github.com/noasden/VIPT/issues/13) Steps of light near lamps | Fridges corrected in 0.4.2, confirmed by the reporter. Awnings and cloth beside a lamp, and dark blocks indoors, corrected in 0.4.3. Not checked under a cooker hood |
| [#14](https://github.com/noasden/VIPT/issues/14) Lamp shadows too soft | Corrected in 0.4.2, confirmed by the reporter |
| [#15](https://github.com/noasden/VIPT/issues/15) A line of light between an object and its shadow | Corrected in 0.4.2, confirmed by the reporter. In 0.4.3, things that the rays' scene lacks keep their shadow under lamps |
| [#16](https://github.com/noasden/VIPT/issues/16) Characters lack their own shadows | Corrected in 0.4.2, confirmed by the reporter for the shadow of the hair |
| [#17](https://github.com/noasden/VIPT/issues/17) Light tubes that flicker in a shop | Corrected in 0.4.3 on the tubes found here. The shop of the report was not found |
| [#18](https://github.com/noasden/VIPT/issues/18) Pale patches that come and go at night | Corrected in 0.4.3, checked at a marina at night |

Also reported and not seen here: rear lights and foliage that flicker, dark spots on skin close by, a hard line in shallow water near the shore, a car body missing for a frame with frame generation. Light that flickers in clubs and a tanker that is black underneath were reported too, but no club and no such tanker were found to check. A picture or a short video with the build, the place and the hour helps a lot.
