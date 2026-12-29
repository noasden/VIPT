# Compatibility

VIPT needs Windows, an NVIDIA RTX card, and a build that runs DLSS Ray Reconstruction. It finds the game's rendering passes by itself. Where it does not find all it needs, the game keeps its own light, and the F1 menu and `mods\VIPT\log.txt` say why.

## What was tested

Everything on one PC: RTX 3060 Ti 8 GB, 16 GB of RAM, 1440p, DLSS Balanced and Quality.

| Build | During development | The light of 0.4.0 |
|---|---|---|
| VODKA 0.9.2 | Day, night, rain, interiors, the four profiles, F1, F2, F4, DLSS changes, frame generation, install and remove | Day, sunset, night, F1, F4 |
| larp-more-better 0.9.1 | Day, sunset, night, F1, F4, install and remove | Day, night, F4 |
| vodka-continued 1.1.3 | Day, night, hotel room, F4, DLSS changes | Night |
| Tequila Classic 0.8.2 | Day, night, hotel room, F1, F4, install and remove | Day, night, F4 |

The zip of 0.4.0 was put into all four, taken out and put back: only VIPT's own files came and went.

Not tested with 0.4.0: other cards, DLAA, 4K, the Light, High and Max profiles, rain, and frame generation outside VODKA.

## What differs from build to build

- **VODKA, vodka-continued:** `mods\vipt.dll` is all it takes.
- **Tequila Classic:** opens the graphics card before it loads its mods. The installer also puts a small loader, `winmm.dll`, beside `tequila.exe`. Its frame rate is uneven, with or without VIPT.
- **larp-more-better:** the only one of the four that does not come from VODKA. It gives the game's data to its programs in another way, so VIPT has a part of its own for it, and more problems can be expected there. The same loader goes in the `mods` folder. With path tracing turned off by F4, its own mirrors stay at half size until a restart. To compare with the original picture, remove VIPT and start again.

The loader hands everything on to Windows' own `winmm.dll`. If a file of that name is there already and is not VIPT's, the installer stops and changes nothing.

## Frame generation

It is the build's own: turn it on or off in F10. VIPT does not touch it. Whether it works depends on the build and the card.

## Not supported

Tequila Native, AMD and Intel cards, Linux. Other builds and other mods were not tested.
