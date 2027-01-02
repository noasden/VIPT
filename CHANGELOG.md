# Changelog

## 0.4.3

Tested with VODKA 0.9.2, vodka-continued 1.1.5 (Legacy), Tequila 1.1.0 (Classic) and larp-more-better 0.9.1.

**Flicker and dots**

- **Night:** the pale patches that came and went on walls, floors and piers are gone in the places that were checked (#18).
- **Light tubes built into slats** no longer come and go with the frame (#17).
- **No more steps of light and black squares on awnings and cloth beside a lamp (#13)**, still or in motion.
- Dark squiggles in still shade, and blotches on fridges and shelves, are gone.

**Reflections**

- **Water at night shows the far shore again.** Out on a bay, lit towers, bridges and the Ferris wheel were all but missing.
- **Distant trees in mirrors, windows and water are the real trees**, with their own colours and the holes in their crowns. They were plain green shapes.
- What the eye sees too takes its paint, dirt, stickers and glow from the picture on screen.
- Wet lawns shine less white in a storm. They are still brighter than in the original.

**Shadows**

- Plants on walls and on planted car parks some way off are shaded like the rest. They were pale and flat.
- No light comes through the walls of a car park any more, and distant shadows no longer change when the game swaps a tree or a bin for a simpler one (#3).
- Things lamps light that the rays' scene lacks keep their shadow (#15, #17).
- Shallow water is no longer darkened twice.

**Speed**

- About the same as 0.4.2 in the four places measured. The smoothing of light on skin does less work, after a change by tikD1337 (#12).

**Menu**

- The Compare line no longer shows over the pause menu.
- The game no longer gets the controller while F1 is open. Not tried with a real controller yet.

## 0.4.2

Tested with VODKA 0.9.2, vodka-continued 1.1.5 (Legacy renderer), Tequila 1.1.0 (Classic renderer) and larp-more-better 0.9.1.

**Shadows of lamps**

- **As crisp as the game means them (#14).** The game keeps two sizes of a lamp: one for its brightness, one for its shadows. VIPT used the first, more than ten times as large for some lamps, and many shadows indoors were a blur or gone. There is no setting for it: it was a bug.
- **Things on tables and floors have their shadow right where they touch (#15).** Rays started a few millimetres above the surface and skipped the next four: a thin line of light ran between an object and its shadow. Tools and cups that had no shadow at all also needed the right size of the lamp, above.
- **People have the shadow of their own hair on their face under lamps (part of #16).** The scene the rays travel through has a bare head under the hair.
- **Straight-edged dark blocks in car parks are gone (#3).** Simplified shapes that the game does not draw close by stood in the way of the rays.
- **Large things too:** a car lift in a workshop casts its shadow on the floor, as in the game. It had none.

**Light**

- **The steps of 8 x 8 pixels beside light tubes are gone (#13)**, seen on an open fridge and in a hotel bar. The same was corrected for cooker hoods, but not checked in game.
- **Metal beside a light tube shines along the whole tube.** It showed one spot of light at the tube's middle.
- **Petals, white plastic and coloured panes let light through in their own colour.** VIPT took them for leaves and gave that light a leaf's green tint.
- **Night water shows the lit underside of bridges**, fainter than the game's own water does. It was missing.

**Speed**

- The same as 0.4.1, measured in four places on VODKA with the camera still. Some sums are made once instead of many times, and data that is not used is no longer read. Three of the four changes of #12, by tikD1337, are in. The fourth was slower on an RTX 3060 Ti.

**Builds**

- The installer knows Tequila 1.1.0.

## 0.4.1

Tested with VODKA 0.9.2, vodka-continued 1.1.5 (Legacy renderer), Tequila 1.0.0 (Classic renderer) and larp-more-better 0.9.1.

**Builds and start**

- **vodka-continued 1.1.4 and later** work, with the Legacy renderer. These builds have path tracing of their own inside, an experiment that is off by default: the installer of 0.4.0 took them for an old VIPT and refused them. Where the mod was put in by hand on an NVIDIA card, F1 said "Not made for this build yet". Leave the build's own path tracing off: the two do not run together.
- **Raw reflections** (`raw_reflections` in VODKA and vodka-continued): VIPT's own reflections go in there too. They were black, and smeared as the camera turned. Checked in game on VODKA only.
- **Tequila with Max Ray Tracing:** reflections on glossy floors no longer slide as the camera turns, and metal is no longer darker than without path tracing (#3).
- "Making room for a larger picture" and "Getting ready" no longer stay there without a word. F1 gives the reason, and pressing F4 twice tries again after a refusal. After five minutes it says to pick a lower DLSS mode or to restart, and the next start does not take up the size that got stuck.
- A change of DLSS mode, or a single picture without Ray Reconstruction, no longer turns path tracing off.
- While path tracing waits, or cannot make a frame, the picture is the game's own in full, its lamp shadows too.
- Ultra-wide screens on cards with 12 GB or more: the very first start prepares the right picture size at once. Not tried on such a screen.
- The settings of the last session are read before the first picture. F4 pressed while loading used to change the default ones.
- F1 no longer asks for DLSS when it is on and something else is in the way, nor in the main menu and while the game is loading (#8). It names what keeps VIPT out: the build's own path tracing, or a switch such as `LARP_LEAN_SHADERS` or `LARP_PROMOTE_BINDINGS=0`. In the Native renderer of vodka-continued VIPT does not start at all, and F1 stays closed: choose Legacy.
- Installer: it reads the version of vodka-continued, takes the right program where an old `vodka.exe` lies beside it, and no longer ends a removal with a false warning.

**Menu**

- F1 has a new look, with a mark of its own, and is sharp at every screen size.
- New switch: **Path Traced Shadows**. Off gives the sun's shadows back to the game. On by default.
- Compare (F2): the menu named the wrong sides. The game's own light is on the left, path tracing on the right. The line between them is drawn over the finished picture: it no longer takes the colour of the scene, nor leaves a second line behind as the camera turns.

**Shadows**

- Hedges and plants in pots have their shade on the ground again.
- Distant trees and thin things have their shade again where the game's far shadow map knows it and the rays do not. Distant woods are no longer pale yellow under a low sun (#3).
- Power lines have their shade on the ground. Most of it was lost. Checked on VODKA only.

**Reflections, water and materials**

- The sea, rivers and pools are in reflections. They were a black hole.
- No dark band over the horizon in reflections.
- Half-shiny floors: Ray Reconstruction gets the right distance of what they mirror. The difference was too small to see in the one place tried.
- Lit signs and traffic lights have their own colour and strength in reflections. Many were pale, or next to nothing. The same was corrected for tubes and screens placed in series, but none was found in the game to check it.
- Things placed in series have their own colour in reflections and in the light they send on, not that of their model.
- People have their hair in windows, mirrors and water. They were bald (#10).
- The glowing bears in the bay: no more white squares and black spots, and each glows in the water in its own colour.
- Clear, shallow water: no more straight edges and faceted shapes on the bottom, and things that stand in the water no longer show as if they lay on it. Corrected in the code, not met here in game: a hard line can remain near the shore.
- Metallic car paint keeps its clear coat in the respray preview instead of turning almost black. By tikD1337 (#9).
- Chrome and varnish no longer lose most of their reflection on parts that the rays' scene lacks, and curved metal has the highlight its roughness asks for.
- No more black dots on shiny things with relief, such as mosaics and thin trims. Found by reading the code, not seen in game.

**Light**

- No more bright line at the foot of walls, mats and boxes.
- Curtains, blinds and plants next to a lamp: light is no longer cut in steps of small squares.
- Haze: no more bright rim around roofs and corners at night, left over from the light of the day.
- No straight border on facades where the boxes of the light memory change size.
- Bounced light on a wall no longer goes up or down with how bright the rest of the picture is, for instance after a quick turn towards a neon sign. Checked by calculation, not seen in game.

**Speed**

- Parts of the picture that counted as new again and again got up to four times the rays they needed. They no longer do. With the camera still, on an RTX 3060 Ti at 1440p DLSS Quality (vodka-continued 1.1.5), this change alone took the mod's own time on the card from 26.3 to 22.1 ms a frame in a shopping street by day, from 29.8 to 25.8 ms in a neon street and from 35.4 to 33.7 ms in a hotel lobby, both at night.
- The other changes cost 0.5 to 4 % of the time of a frame in the three places measured on VODKA, the most in the hotel lobby: there 0.4.1 is not faster than 0.4.0. On Tequila with Max Ray Tracing, where 0.4.0 lost its reflections, they cost 2 to 3 ms a frame.

## 0.4.0

The first version that is a mod of its own.

**Installation and builds**

- VIPT is a library, `mods\vipt.dll`, that the build loads. No modified build and no launcher any more.
- Works with VODKA 0.9.2, vodka-continued 1.1.3, Tequila Classic 0.8.2 and larp-more-better 0.9.1. It reads from each build's own shader cache where that build puts what it needs.
- `Install VIPT.cmd` and `Remove VIPT.cmd`: they know the build, stop if a file of another mod is in the way, and change nothing else.
- Nothing in the build's settings is forced or locked: DLSS, Ray Reconstruction, the game's own options and frame generation are yours, in F10. The old launcher set them again at each start.
- Path tracing is turned on and off with F4 (F3 before). The F1 menu is a window of its own and shows why when path tracing cannot run. It no longer opens twice for one press.

**Shadows**

- The shadows of the sun and of the lamps are traced, no longer blended with the game's. Its shadow map only adds what the rays' scene lacks: trees that move in the wind, and now and then a palm.
- The shade of trees moves with the wind, and no longer changes as you walk away from it.
- Objects indoors no longer have a halo without shadow around them (#3).
- Rays no longer meet the underside of the terrain, which drew black shapes on gravel and mud (#5).
- Small objects near a lamp keep their shadow from one step to the next (#6), and it is no longer drawn twice when they move.
- No more square of shade by the pool, nor black areas in a car park on ultrawide screens.

**Light**

- Much less noise on skin and clothes: people keep what earlier frames knew of the light on them.
- Light no longer leaks through walls and floors by way of the light cache.
- Plants and hedges are no longer nearly black: light goes through their leaves. It no longer goes through mossy ceilings, which turned green.
- Curtains under a strip light are no longer cut into squares.
- Distant woods are no longer flat and too bright.

**Reflections, water and materials**

- Water at night mirrors distant lamps, lit windows, trees and piers, and lamps that have just left the screen.
- Vehicles in reflections show their dirt, wear and rust.
- Half-shiny floors no longer show coloured patches at the foot of walls.

**Stability**

- The light cache no longer stops after a change of DLSS mode. In one hotel that had cost more than half of the frame rate.
- A picture too large for the card's memory is refused with a message in F1 instead of being tried.
- larp-more-better: no more bright green under vehicles, nor a background that turned grey for a second or two.

What was tested and what remains: [Compatibility](docs/COMPATIBILITY.md), [Known issues](docs/KNOWN_ISSUES.md). No gain in speed over 0.3.4 is claimed.

# Up to 0.3.4

These were whole builds, made on VODKA. They are no longer offered; `pt/` and `F3` below belong to them.

## 0.3.4

VODKA 0.9.2.

- **Dark walls at night no longer drift from one colour to another.** What rare, very bright rays bring is given back evenly to all that lies around. It was averaged over too few frames, and whole walls breathed with it. In the game, on one hotel front, the places that moved most went from 8 to 10 % down to 5 to 6 %, about as much as without path tracing. On a second one they went from 15 % to 7 to 11 %; the game alone has 3 to 5 % there.
- **Shade near lamps gets the light it was missing.** Where a lamp stands close to a wall, what our rays found there was cut far too low before it was kept, and everything that wall lights stayed too dark. Against a reference of thousands of rays, the darkest parts of a lit front had lost 9 % once settled. Now 2 %. No more noise, and light follows as fast as before.
- **The grain of plaster under grazing light is back.** The denoiser is told where the light comes from, so that relief is not taken for noise. A lamp that shines along a wall counted for far too little there. Fine grain on such a wall is now as strong as in the game without path tracing.
- **Walls no longer start from nothing as the camera moves.** Our memory of the light is kept in boxes, small ones near the camera and larger ones farther off. Where the size changed, the new boxes knew nothing and the wall showed dark squares until they had learned. They now take over what the box of the size above or below knew. On a test wall, with the change forced, the darkest tenth stayed at 97 % of its light in the first frame instead of 83 to 88 %.
- **Curtains right under a lamp are lit evenly.** Below a strip light in a hotel room, squares of the cloth were lit by the game and the ones beside them by our rays, with hard steps in between. The rule that leaves a lamp's own shade to the game took the folds of the curtain for one.
- **Trunks with a string of lights around them are lit again.** For our rays the string is one closed shell, a little off the trunk: every ray that left the trunk ran into its inside, and a palm right beside a street lamp stayed dark. The inside of such a shell no longer counts.
- As fast as 0.3.3, in the street at night and by day.

## 0.3.3

VODKA 0.9.2.

- **The game no longer closes itself on the first start of a new version.** The graphics card's driver had to compile the path tracing's shaders within the first picture of the world. Where that took more than half a minute, the game took itself for frozen and quit. They are now made beside the game, from its start; until they are ready the game keeps its own light, and F1 says so.
- **One short freeze on a first start instead of 16 seconds and more.** NVIDIA's driver keeps its shaders by program: in a new folder it knows none. VODKA passes over most of its own shaders while it loads when memory is short, and the first picture then waited for some 300 of them. The ones the first minute in the world draws are now made on the loading screen, under its progress bar. On an RTX 3060 Ti with 16 GB: one freeze of 2.7 s where there were four, of 16.6, 2.6, 4.3 and 3.0 s; the loading takes about 20 s more, that once. The list of shaders comes from the last session: where that one was at night and this one by day, there were two freezes, of 4.9 and 2.0 s. Without path tracing VODKA starts as it always did.
- **Faster in every profile, for the same picture.** To find the colour of what a ray meets was the longest step of all: every material of the game has its own rule, and the card took them all by turns. Rays that met the same material now go side by side, the materials that take long (vehicles, people, painted walls, signs) have a program of their own, and notes for our log that each ray on a car wrote are gone. In a street by day at 1440p DLSS Quality on an RTX 3060 Ti, path tracing alone takes 14.7 ms a frame instead of 18.9 in Normal, 23.3 instead of 29.6 in High, 25.6 instead of 33.3 in Max. At night Normal goes from 18.0 to 14.3 ms and Max from 33.3 to 26.8. With the game around it that is 6 % more FPS in Normal, 9 % in the rain, 10 % in Max. The large program, for DLAA and 4K, has the same change; it was timed on the test scenes only.
- **Coloured spots that came and went at night.** Each vehicle that passed made the whole picture forget the light it had gathered, several times a second in a busy street. Its lamps no longer count for that. In the game, on still grass beside a road: 23 times fewer flickering squares.
- **Windows and water at night have their colours again.** When the game was started at night, everything glass and water mirrored was grey: the list of materials was the one noted by the sun's pass, which does not run at night.
- **Max is faster in DLAA**: 12 to 13 % less time per frame on the test scenes, at 2560x1440 on an RTX 3060 Ti. No pixel gets more rays than it had at 1440p Quality, where that was already the bound. The picture is 0 to 4 % further from the reference than without that bound, about where High is. The standard program and the other profiles are as they were.
- **High and Max trace the paths they promise.** At 1440p Quality there is no room for two or four paths in every pixel, and what was left was rounded down: both traced as many rays as each other. Now what fits is shared between the pixels, others in each frame. Max also takes three lamps a pixel instead of two. On the test scenes Max costs 1.6 to 4 ms more a frame on an RTX 3060 Ti.
- **Dark patches after a change of picture**: when more rays were asked for than fit, the pixels left out learned that no light comes there, and High and Max stayed less exact than Normal for seconds. They now wait for their turn and keep what they knew.
- **A Path tracing tab in F10**, the last one, with what F1 offers: on and off, side by side, profile, picture, restart, what is running. It works with a controller. F1 stays as it was. A run without path tracing has VODKA's own tabs only.
- **Both menus say what becomes of VODKA's settings**: which are forced on, switched off, replaced or better kept off. The tab gives each one's reason and your own value, and those rows carry a "Path tracing" mark in the other tabs of F10.
- **DLSS Quality and Balanced at 4K**, for cards with 12 GB or more. Until now 4K was always DLSS Performance. That stays the recommended one there; on 3440x1440, Quality is now possible too. They use the program that DLAA uses.
- **DLAA takes 627 MB less video memory**: 966 MB for the path tracing instead of 1593, for the same picture. The room kept for sizes that DLAA never had is gone.
- **The shade of trees is path traced.** It was the game's own: one dark patch with its "Soft shadows" on High, as sharp as a knife on Low. Now the rays alone say it: sharp near what casts it, softer the farther up the branch is, as the size of the sun makes it. As much light gets through as in the game's sharpest shade, and it flickers less. Trees so far off that the rays only know them as solid lumps keep the game's shade, and so do people under leaves.
- "Soft shadows" is set to Low, at no cost: on higher values the game's shade is so blurred that it hides light from the rays.
- **What path tracing replaces is set to its lowest value**: the game's own reflections and sun shadows are now on Low, as local light shadows were. In the street, under clouds, in full sun and at night, the picture looked the same. A value you had chosen yourself stays.
- **What these settings cost, measured** on an RTX 3060 Ti (8 GB), DLSS Quality at 1440p, path tracing on. Shadows, reflections and global illumination on Ultra: less than half the FPS, because they overflow the video memory. Every light setting on High: about 20 % slower. VODKA's original values: the same FPS as the pack's.
- **Your own settings or the optimised ones, from the menus**: F1 and F10 can start the game again with those of the pack (**Optimised**), or with yours as you had them (**Your own**), to compare. Path tracing goes over them either way. Each set keeps what you change in it.
- The tab says "High VRAM and RAM usage" for DLAA, and for the pictures at 4K that need as much.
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
