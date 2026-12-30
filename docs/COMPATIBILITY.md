# Compatibility

VIPT needs Windows, an NVIDIA RTX card, and a build that runs DLSS Ray Reconstruction. It finds the game's rendering passes by itself. Where it does not find all it needs, the game keeps its own light, and the F1 menu and `mods\VIPT\log.txt` say why.

## What was tested

Everything on one PC: RTX 3060 Ti 8 GB, 16 GB of RAM. 1440p with DLSS Quality, unless something else is said below.

| Build | Version | Renderer | What was tested in 0.4.1 |
|---|---|---|---|
| VODKA | 0.9.2 | its only one | The 15 places below, F1, F2, F4, frame generation, DLSS changes |
| vodka-continued | 1.1.5 (1.1.3 during development) | Legacy | The 15 places, F1, F2, F4 |
| Tequila | 1.0.0 (0.8.2 during development) | Classic | The 15 places, F1, F2, F4, Max Ray Tracing, DLSS Performance |
| larp-more-better | 0.9.1 | its only one | The 15 places, F1, F2, F4 |

The 15 places: streets, a harbour, a forest, a beach front, a bay, a hotel lobby and room, a garage and a shop window, by day, at sunset, at night and in the rain, each with path tracing on and off.

The last two changes came late. The one that saves rays was there in all 15 places on Tequila and larp-more-better, but only in a few places on VODKA and vodka-continued. The shade of power lines was checked on VODKA only.

Frame generation was tried at 2x on VODKA, with XeSS, and with DLSS through a community unlocker, as this card has no DLSS Frame Generation of its own. DLAA was tried at 1080p.

Not tested with 0.4.1: other cards, 3440 x 1440, 4K, DLAA at 1440p on a card with 12 GB, 3x and 4x frame generation, FSR frame generation, frame generation outside VODKA, ReShade, vodka-continued 1.1.4 itself.

## What differs from build to build

- **VODKA:** `mods\vipt.dll` is all it takes.
- **vodka-continued:** the same, with the **Legacy** renderer. From 1.1.4 on, new installs start on Native: choose Legacy in the launcher. These versions need VIPT 0.4.1, and have path tracing of their own (Settings, Graphics, Experimental): leave it off, the two do not run together.
- **Tequila:** with the **Classic** renderer, `tequila.exe`, which is the one it starts with. It opens the graphics card before it loads its mods, so the installer also puts a small loader, `winmm.dll`, beside `tequila.exe`. Its frame rate is uneven, with or without VIPT.
- **larp-more-better:** the only one of the four that does not come from VODKA. It gives the game's data to its programs in another way, so VIPT has a part of its own for it, and more problems can be expected there. The same loader goes in the `mods` folder. With path tracing turned off by F4, its own mirrors stay at half size until a restart. To compare with the original picture, remove VIPT and start again.

The loader hands everything on to Windows' own `winmm.dll`. If a file of that name is there already and is not VIPT's, the installer stops and changes nothing.

## Frame generation

It is the build's own: turn it on or off in F10. VIPT does not touch it. Whether it works depends on the build and the card.

## Not supported

The Native renderers of vodka-continued and Tequila, AMD and Intel cards, Linux. Other builds and other mods were not tested.
