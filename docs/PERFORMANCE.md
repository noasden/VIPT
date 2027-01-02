# Performance

Path tracing is heavy on every card. How fast it runs depends on the place, the build, the resolution before DLSS, the profile and the video memory.

## Measured

Normal profile, without frame generation, camera at rest.

| Card | Picture | Place | FPS | Version |
|---|---|---|---|---|
| RTX 3060 Ti 8 GB | 1440p, DLSS Quality | Street by day, VODKA | 19 (53 ms) | 0.4.0 |
| RTX 3060 Ti 8 GB | 1440p, DLSS Quality | Neon street at night, VODKA | 12 (84 ms) | 0.4.0 |
| RTX 3060 Ti 8 GB | 1440p, DLSS Quality | Near the same street at night, the other three builds | 13 to 14 (73 to 78 ms) | 0.4.0 |
| RTX 3060 Ti 8 GB | 1440p, DLSS Balanced | Busy street by day, VODKA, vodka-continued and LMB | 17 to 18 (55 to 60 ms), 24 to 25 with VIPT off | Before the last fixes of 0.4.0 |

The places differ from line to line, so the lines do not compare the builds. At the same place VIPT costs about the same on VODKA, vodka-continued and LMB. Tequila's frame rate is uneven, with or without VIPT.

**0.4.3 against 0.4.2:** the time of a whole frame, on an RTX 3060 Ti at 1440p DLSS Quality with VODKA 0.9.2, Normal, camera still, the two taking turns in one session. About the same speed.

| Place | 0.4.2 | 0.4.3 |
|---|---|---|
| Forest by day | 56.4 ms | 56.6 ms |
| Neon street at night | 71.4 ms | 71.3 ms |
| Hotel lobby at night | 66.2 ms | 65.2 ms |
| Bay at night | 48.3 ms | 47.7 ms |

**0.4.2 against 0.4.1:** measured the same way, in another session. The differences are no larger than those between two runs of the same version.

| Place | 0.4.1 | 0.4.2 |
|---|---|---|
| Forest by day | 56.8 ms | 56.6 ms |
| Neon street at night | 67.9 ms | 67.3 ms |
| Hotel lobby at night | 63.5 ms | 63.3 ms |
| Bay at night | 57.8 ms | 57.9 ms |

**0.4.1:** the mod's own time on the card, without Ray Reconstruction, on an RTX 3060 Ti at 1440p DLSS Quality with vodka-continued 1.1.5, camera still, before and after the change that saves rays. "Before" is 0.4.1 without that change, not 0.4.0: the other fixes cost 0.5 to 4 % of the time of a frame in the three places measured on VODKA. The FPS were not measured again.

| Place | Before | After |
|---|---|---|
| Shopping street by day | 26.3 ms | 22.1 ms |
| Neon street at night | 29.8 ms | 25.8 ms |
| Hotel lobby at night | 35.4 ms | 33.7 ms |

No gain in speed over 0.3.4 is claimed: the mod works out more than 0.3.4 did, and still takes longer.

**Earlier versions, for reference only:** 16 to 17 FPS with 0.3.4 on an RTX 3060 Ti (1440p DLSS Quality, busy street, Normal) and 14 with Max. About 22 FPS reported on an RTX 5080 (1440p DLAA). About 34 FPS reported on an RTX 5090 (3440 x 1440, DLSS Ultra Quality, Max). The two reports were not made under controlled conditions.

## Video memory

| Picture | Meant for |
|---|---|
| 1440p and 3440 x 1440 with DLSS Quality or lower, 4K with DLSS Performance | 8 GB |
| 1440p DLAA, 4K with DLSS Balanced or Quality | 12 GB |

With less than that, the game keeps its own light and F1 says so. It is no promise: with 8 GB the memory is nearly full at 1440p already, and other programs take their share.

## What helps

1. Profile **Light**, or a lower DLSS mode. Balanced costs some detail in fine shadows.
2. Leave the game's own ray tracing options off ultra in F10. Path tracing takes the place of its shadows, bounced light and reflections, and with all of them on ultra an 8 GB card lost half its frame rate.
3. Close what else uses the card: browsers, video, overlays.

Frame generation is in the build's settings. It adds pictures in between: the light is still worked out at the base rate.

## Sending figures

Give the version of VIPT and of the build, the card and its memory, the processor, the resolution, the DLSS mode, the profile, the place, the time and the weather, whether frame generation was on, and the FPS with F4 on and off at the same spot.
