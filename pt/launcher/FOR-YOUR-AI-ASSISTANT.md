# VODKA path tracing 0.3.4 (made on VODKA 0.9.2): instructions for an AI assistant

You are helping someone who already has the game (the Xbox build, run by VODKA) and a working **VODKA 0.9.2 or 0.9.1** with its shaders already compiled (0.9.2 uses the shaders of 0.9.1 as they are). This pack is a separate copy of VODKA 0.9.2, changed so that path tracing replaces the game's lighting. It contains no game, no save, no shader cache, and none of the files of NVIDIA, Microsoft and SDL that VODKA needs (see "The files of NVIDIA, Microsoft and SDL").

The person can also do everything alone by double-clicking `Play.cmd`: the same steps happen, with questions on screen. `README.txt` explains that way.

## What to do

1. Extract the zip (see "Where to extract it").
2. Check that VODKA is closed. If it is open, ask the person to save and close it. Do not close it yourself.
3. Check, without writing anything:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\launch.ps1 -Check
   ```

   Read everything it prints: folders, the save it takes, what it would download, and the list of settings that will change (before -> after). Show that list to the person. If something has to be downloaded, tell them what, from whom and how large, and wait for their yes: the next step does it without asking.
4. If a yellow line says a more recent save exists elsewhere, **ask the person which one they want**. Do not choose for them. If a yellow line is about the cache, use the one their VODKA uses.
5. Install. This fetches the missing files, saves their settings, copies their save, sets the path tracing settings and copies their key bindings. It starts nothing. Without `-Resolution`, it takes the resolution of the screen:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\launch.ps1 -Install -Preset normal -Image quality
   ```

6. Tell the person where their settings were saved (the script prints the folder), then ask them to double-click `Play.cmd`.

## Rules

- Do not change their original VODKA, its settings, its save or the game's folder. The pack works on a **copy**, in `data\`.
- Only one VODKA open at a time. Ask before closing the game: unsaved progress would be lost.
- If you start the game yourself, go through `explorer.exe`, or it may close together with you:

  ```powershell
  explorer.exe "D:\VODKA-PathTracing\Play.cmd"
  ```

- `vodka.exe` is not signed: Windows may show a warning. That is the person's decision. Do not work around the antivirus.
- On the title screen, the game waits for the person to press F. It is not frozen.
- The first start of a new version loads longer than the others. Let it finish.

## The files of NVIDIA, Microsoft and SDL

`nvngx_dlss.dll`, `nvngx_dlssd.dll` (Ray Reconstruction), `D3D12Core.dll` and `SDL3.dll` have their own licences and are not in the zip. The launcher copies those the person's VODKA already has, then runs `vodka-0.9.2\scripts\get-runtimes.ps1`, VODKA's own script. That one checks all four (SHA-256, signature) and downloads the missing ones, or those of another version, from GitHub (NVIDIA, SDL) and NuGet (Microsoft): 140 MB at most. Without internet, VODKA's own launcher can install them beforehand: System, Runtimes, with Ray Reconstruction.

## Where to extract it

A simple folder, for example `D:\VODKA-PathTracing`. Not inside the game's folder, nor VODKA's. Allow about 1 GB of free space.

If the person later played with their normal VODKA, their latest save is not in the pack. The script says so in yellow. To take it, add `-UseMySave`: the pack's save is put aside, not deleted.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\launch.ps1 -Install -UseMySave
```

## Coming from an older version of the pack

Close the game, then copy **what is inside** the zip's folder over the old pack's folder and replace the files. `config.json`, `data\` (the progress made in the pack), `settings-backup\` and the key bindings are kept. From 0.2.8 or 0.2.9 nothing is to be set again. From version 29, the starting sharpness is updated unless the person had changed it. The old programs in `versions\` and the old `vodka-0.9.1\` folder are not used any more: offer to delete them. In a new folder instead, the pack starts again from the save of the normal VODKA, and progress made in the old pack is not in it.

## The settings

The pack uses the settings of the PC where the path tracing was tested. The list is in `path-tracing-settings.ini` and can be edited.

- **Always set**: local light shadows, sun shadows and reflections on the lowest value (the path tracing replaces them), soft shadows on `low` (higher values blur the game's shade so much that it hides sunlight from the rays under trees), global illumination on `medium` (it misbehaves a little on `low`), screen effects off (motion blur, depth of field, vignettes, heat haze).
- **Put back to the original value, only if the person had changed them**: what the path tracing plugs into, such as ray traced shadows, volumetrics, raw reflections or Neural Rendering. Nothing else was tested.
- **Left as they are**: HDR, FPS limit, textures, crowd, traffic, draw distance, key bindings, controller, field of view, Reflex.
- **At every start**: the right DLSS mode, and frame generation off (never tested with the path tracing). Mods are off too.

They are set once. What the person changes afterwards in the F10 menu stays.

Before anything is changed, everything is copied to `settings-backup\<date>\`: `settings.ini` (the pack's copy before the change), `your-vodka-settings.ini`, the key bindings and the configuration of VODKA's launcher. The originals are never modified.

To put the person's own settings back in the pack, or return to the path tracing ones:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\launch.ps1 -MySettings
```

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\launch.ps1 -PathTracingSettings
```

In game, F1 and F10 (Path tracing) offer the same choice for the next start: **Optimised** or **Your own**. Each set is kept apart, with what is changed in it, so going from one to the other loses nothing. The menus call `launch.ps1 -Settings mine` or `-Settings pathtracing`. `-PathTracingSettings` is different: it writes the tested values again.

**Optimised** is the one to play with. **Your own** is there to compare: path tracing goes over the light settings either way, so high values cost without showing. One exception: with "Soft shadows" above Low, less sun gets through trees. Measured on an RTX 3060 Ti (8 GB), DLSS Quality at 1440p, path tracing on. The path tracing itself has become 4 to 5 ms faster since; the differences between the rows are what counts:

| Light settings | Time of the card a frame |
|---|---|
| Pack | 66 ms at night, 59 ms in the sun |
| All at their lowest | 66 ms at night, 57 ms in the sun |
| VODKA's original values | as the pack |
| All on High | 72 ms in the sun |
| Shadows, reflections and global illumination on Ultra | 152 ms at night |
| All on Ultra | 160 ms at night, 170 ms in the sun |

Ultra asks for 9 to 10 GB of video memory: on an 8 GB card that overflows, and everything slows down. A card with more memory loses less.

With their own settings, the game may take other steps than the tested ones: if the picture is broken or the path tracing does not turn on, use `-PathTracingSettings`.

### What each VODKA setting does while the path tracing is on

Checked in the code. The path tracing does not override everything: it replaces the light, the shadows and the reflections **on surfaces**. The rest of the game's picture is untouched.

| VODKA setting | While path tracing is on |
|---|---|
| Ray Reconstruction | Ignored: always on, model F (E on drivers older than 580). With F3 off, your own choice counts again |
| Upscaler | **Must be DLSS.** With FSR, XeSS or the game's own, the path tracing pauses and F1 says so: nothing else can clean its picture |
| Upscaler mode | Counts: it is the number of pixels that are path traced, so the setting that changes FPS the most. Use F1 or `Play.cmd` to change it, because DLAA, and Quality at 4K, need the other program |
| Upscaler sharpening, sharpening filter | Count. Sharpening also sharpens what noise is left, but no longer in flat areas |
| Global illumination | Replaced: the rays and probes it pays for are skipped. `medium` is kept because the few steps that remain misbehave a little on `low` |
| Local light shadows | Replaced on surfaces. The game still draws them for headlights, haze and hair: `low` is enough |
| Sun shadows, sun screen-space shadows | Replaced on surfaces. The game still draws its shadow maps, which haze, hair and the far distance use: `low` is enough. Leave the screen-space ones on default |
| Ray-traced sun, local, distant and moving shadows | Replaced: leave them on their original value, they would be paid for twice |
| Reflections | Replaced. Ours are traced at the full size of the picture whatever this says: `low` |
| Raw reflections, full-detail reflections | Leave on default: they change the very steps the path tracing uses |
| Water reflection size, water lighting | Mostly replaced near the camera (sea, rivers, pools). They still count in the distance |
| Volumetrics, fog lighting | Still the game's, with some of our light added to the haze |
| Lighting, ray-tracing detail (BVH) | Still count: leave on default, nothing else was tested |
| Neural Rendering, frame generation | Off: never tested together |
| Motion blur, depth of field, vignettes, heat haze | Still count, on top of the picture. The pack turns them off, turn them back on if you like them |
| HDR, gamma, colour filter, FPS limit, Reflex, frame pacing | Count as usual |
| Textures, anisotropic filtering, draw distance, crowd, traffic, vehicles | Count as usual. More things on screen also make every ray slower |
| Mods | Off in this pack |

With **F3 off**, every setting counts again, *with the values the pack has set*: local light shadows, sun shadows and reflections are then on `low`. To compare fairly with the original game, use their normal VODKA.

## If a folder is empty or wrong

Create or fix `config.json` next to `launch.ps1` (double every `\`), then run `-Check` again:

```json
{
  "game": "D:\\Game\\game_scarlett_master.exe",
  "cache": "D:\\Vodka\\cache",
  "save": "D:\\Vodka\\data",
  "vodka": "D:\\Vodka\\v0.9.2",
  "resolution": "2560x1440",
  "preset": "normal",
  "image": "quality"
}
```

- `cache`: the folder that **contains** `shaders`, the one their VODKA already uses. Otherwise everything is compiled again and the first start is very long. If they start VODKA with a script, look for `LARP_CACHE_DIR` in it.
- `save`: the folder that **contains** `7952987A` (`LARP_DATA_DIR` in a script).
- `vodka`: their VODKA folder, to copy the key bindings. Optional.
- `image`: `quality`, `balanced`, `performance` or `dlaa` (see "Resolution").

NVIDIA driver: 580 or newer recommended. Below that, the denoiser uses an older model.

## In game

- **F1**: the path tracing menu. State (On, Starting, Paused with the reason, Off), FPS and video memory, what the picture is made of, every key, the four profiles (applied at once), the picture (DLSS Performance, Balanced, Quality, DLAA) and the VODKA settings (Optimised, Your own). The last two need a restart: the button must be pressed twice, closes the game and starts it again through `launch.ps1`. **Unsaved progress is lost**, so save first. Mouse, keyboard or controller.
- **F10, Path tracing** (the last tab): the same as F1, in VODKA's own menu, so also with a controller. It lists each VODKA setting the path tracing forces, switches off or replaces, with the reason and the person's own value.
- **F3**: path tracing on / off. Stand still for 2 or 3 seconds afterwards, the picture settles.
- **F2**: split screen, original on the left, path tracing on the right. The path tracing must be on.

If F1, F2 or F3 opened a VODKA menu, the pack puts that menu back on its original key.

Wait about a minute after the save has loaded before judging the picture.

## Presets

They can be changed in game, in the F1 menu.

| Preset | What for | State |
|---|---|---|
| `light` | fastest, a little more noise | Tried in game with version 29 |
| `normal` | the best balance, recommended on every card | The one that was tested |
| `high` | twice the paths asked for, 2500 m | Tried in game with version 29 |
| `max` | even more, 8 bounces, 3500 m | Tried in game with version 29 |

No pixel gets more than about 2.5 rays (2 at 4K performance and in ultrawide DLAA): `max` asks for four and shares what fits between the pixels, others in each frame. `high` and `max` are each a little closer to the truth than the one before; the difference is small. Start with `normal`, then try the others if there are FPS to spare.

## Resolution

The launcher and the F1 menu offer the same pictures, and pick the right program by themselves:

| Picture | Program | 1920x1080 | 2560x1440 | 3440x1440 | 3840x2160 |
|---|---|---|---|---|---|
| `-Image quality` | standard, or **large** | DLSS quality | DLSS quality | **DLSS quality** | **DLSS quality** |
| `-Image balanced` | standard, or **large** | DLSS balanced | DLSS balanced | DLSS balanced | **DLSS balanced** |
| `-Image performance` | standard | DLSS performance | DLSS performance | DLSS performance | DLSS performance |
| `-Image dlaa` | **large** | **DLAA** | **DLAA** | **DLAA** | refused, too heavy |

In bold: with the large program, `versions\vodka-pt-0.3.4-large.exe`. The others use `versions\vodka-pt-0.3.4.exe`. Recommended: quality up to 2560x1440, balanced at 3440x1440, performance at 3840x2160. The launcher only takes the large program when that picture was asked for.

DLAA at 1440p and DLSS quality at 4K both render 3.7 million pixels, 2.25 times as many as quality at 1440p: far fewer FPS, and more video memory (about 530 MB for the path tracing itself, plus what the game and Ray Reconstruction need for the larger picture). They are for cards with 12 GB or more. On an RTX 3060 Ti with 8 GB, and 16 GB of RAM, both filled up: about 6 FPS, and one start out of two closed the game while it loaded. That was before the large program gave 627 MB back; it was not tried there again. On a 16 GB card, quality at 1440p is the picture to compare DLAA with first.

The standard program handles at most 2.1 million pixels per frame. The large one takes 5 million. If a larger picture is chosen in F10 instead of F1 (DLAA at 1440p is 3.7 million), the path tracing pauses, the game's own light comes back and F1 says why.

To change the resolution: `-Resolution 3840x2160`, or `resolution` in `config.json`.

## Sharpness

Both sharpness settings are free, in the F10 menu, Graphics tab ("Sharpness" and "Texture sharpness"):

- **Upscaler sharpening**: works at once. Starts at 0.3 with DLSS, off with DLAA.
- **Texture sharpness**: works at the next start. Starts at `sharp` with DLSS, `soft` with DLAA.

The launcher sets these starting values only when the kind of picture changes, and never touches a value chosen by hand.

Version 29 started at 0.5 and 0.2. On test scenes, that sharpening alone added about a quarter more grain: it was the main cause of the "film grain" look, more than the materials. It is lower now, and flat areas are no longer sharpened.

**Still grainy**: first turn "Upscaler sharpening" off, then set "Texture sharpness" to `soft` and start again, then try `relief=0` in `control.txt`. Note which of the three worked.

## What the path tracing does

- **Light**: sun, sky, lamps and up to 8 bounces, with a memory of the light kept in the scenery, and light paths reused from one pixel to the next (ReSTIR). Rays go more often where light was already found.
- **Shadows**: from the sun and the lamps, fine through foliage, on characters too, with contact shadows that start exactly at the surface.
- **Reflections**: our own rays, windows included. Vehicles keep their real paint, patterns and varnish in them.
- **Materials**: satin, velvet, curtains, brushed metal, facades and paint follow the game's own rules of colour and relief.
- **Water** (sea, rivers, pools): full resolution reflections, sun shadows, waves lit by the way they lean, and near the camera a ray goes through the water to the ground.
- **Denoiser**: NVIDIA Ray Reconstruction.

Still worked out by the game: headlights and tail lights of vehicles (on purpose), part of the water's colour and the sun's glints on it, the lighting of smoke particles and hair, clouds.

## What is new in 0.3.4

- **Walls at night** no longer drift slowly from one colour to another.
- **Shade near lamps** gets the light it was missing, and the grain of plaster under grazing light is back.
- **Moving around**: fewer dark squares on walls while the memory of the light starts anew (measured on a test scene).
- **Curtains right under a strip light** are lit evenly, without square steps.
- **Palms with a string of lights around them** are lit by the lamps beside them again.
- As fast as 0.3.3.

## What was new in 0.3.3

- **First start**: the game no longer closes itself while the card prepares the path tracing's shaders. The loading screen takes longer that once, then the world freezes once for about 3 seconds instead of 16 and more (5 seconds, then 2 more, if the last session was at another time of day). That is normal, and the next starts do not have it.
- **Faster in every profile, for the same picture**: 6 to 9 % more FPS in Normal and 10 % in Max, on an RTX 3060 Ti at 1440p DLSS Quality.
- **Night**: the coloured spots that came and went whenever a car passed are gone, and what windows and water mirror keeps its colours when the game is started at night.
- **High and Max** trace the paths they promise, and Max is 12 to 13 % faster in DLAA than it would be without a bound.
- **DLSS Quality and Balanced at 4K**, for cards with 12 GB or more, and 627 MB less video memory in DLAA.
- The game's own reflections and sun shadows, which path tracing replaces, are on their lowest value.
- The shade of trees is path traced: sharp near what casts it, softer farther away.
- **Optimised or your own VODKA settings**, chosen in F1 or F10 for the next start.
- **A Path tracing tab in F10**, with what F1 offers. It works with a controller.
- Both menus say which of VODKA's settings path tracing forces on, switches off or replaces, and why.

All versions: `pt/CHANGELOG.md` in the source code.

## What was tested, and what was not

**Seen in the real game with this version or the builds that led to it**, on an RTX 3060 Ti (8 GB) at 1440p DLSS quality: a beach by day, a street in the rain, the same street at dusk and at night, a park with lamps, the sea and its foam by night, shop fronts and parked cars from close up, a hotel suite by day and at night, neon hotels, a park, a motorbike ride, the F10 tab, and all four profiles. 12 to 15 FPS in the street at night (its 8 GB of video memory are full, which slows everything down). Flicker measured there with `normal`: the same as in the original game.

**Outside the game, on the same card**: the light, the noise and the speed on test scenes, compared with the version before and with a reference picture, also at the size of DLAA; the project's automatic tests; this launcher.

**Seen in game with earlier versions only**: DLAA at 1440p on an RTX 5080 (about 22 FPS), vehicle paint in reflections.

**Not seen in the real game yet**: the screens of 0.2.9 (tested on a made-up screen, on the card, through the real code), the wave light under piers of 0.2.8, DLSS Quality and Balanced at 4K, the smaller memory of the large program and the bound on Max in DLAA (all three tested outside the game, at the size of DLAA; in the game, DLAA was only seen with `normal`, before those changes).

**Never tested**: frame generation, mods, other cards.

## Known problems

- From far away, facades are a little smoother than in the original game.
- A white marble floor reflects lanterns too little.
- The colour of tinted windows is not always exact.
- Vehicle reflections do not show dirt or every sticker.
- At night, a character seen from behind can be very dark.
- Noise and blur are possible where many lights change in smoke (night club).
- Noise can be seen on characters' clothes, on the shadow side.
- Waves do not cast shadows on each other.
- At night, water mirrors lamps and floodlights, but not the lit windows of distant towers.
- Outdoors, a square shadow can lie on the ground although nothing on screen casts it: the rays hit an invisible plate of the far scenery.
- VODKA itself can say "Couldn't autosave" once in a long while, when Windows holds the save file for a moment. Hold the Retry button: the save goes through.
- A slight flicker can remain in the dark: corners of interiors, dusk, many coloured lamps at once.
- Someone reported that Ray Reconstruction "sometimes breaks". It was not reproduced: in the logs of the test PC it only restarts when F3 is pressed, which takes about a tenth of a second. If it happens, keep `game.err` and note whether path tracing was on.

## Checking that it works

The folder of the last start is written in `logs\latest.txt`. In its `game.err`:

- `PT full: first frame`: the path tracing is running.
- `switched denoiser ... to="Ray Reconstruction"`: NVIDIA's denoiser is on. It is required.
- `PT full: pipeline refused` or `own pipelines refused`: a step was refused, and all or part of the effect is missing. Keep the log.
- `times between presents`: the speed. `median 33.4` means 33.4 ms per frame, so 30 FPS.

These logs contain folder names of the person's PC: ask before sending them to anyone.

## Tuning without restarting

The `control.txt` file in the folder of the last start is read all the time. Write `key=value` pairs separated by spaces, then look at the game. The profiles of the F1 menu write there too. A key removed from the file keeps its last value: to go back, write the old value again. To keep a setting, change the `values` of the preset in `launch.ps1` (the F1 menu keeps the original ones).

| Key | Effect | light | normal | high | max |
|---|---|---|---|---|---|
| `samples` | rays asked per pixel (1 to 16). Beyond about 2.5 per pixel at 1440p quality, the engine gives fewer | 1 | 1 | 2 | 4 |
| `bounces` | light bounces (1 to 8) | 3 | 6 | 6 | 8 |
| `picks` | lamps tried per pixel (1 to 8) | 1 | 1 | 2 | 4 |
| `cells` | pieces of the light memory worked out again each frame, in thousands (1 to 128) | 32 | 48 | 96 | 128 |
| `half` | 1 = every other pixel worked out each frame | 1 | 0 | 0 | 0 |
| `reach` | longest light ray, in m | 1200 | 2000 | 2500 | 3500 |
| `sunreach` | how far something can hide the sun, in m | 1200 | 2000 | 2500 | 3500 |
| `restir` | memory of the light paths: 2 to the power n frames (0 to 5), 0 = off | 1 | 1 | 1 | 1 |
| `share` | neighbours whose path a pixel reuses (0 to 4) | 2 | 2 | 2 | 2 |
| `cache` | 0 = without the light memory | 1 | 1 | 1 | 1 |
| `hints` | 0 = rays not guided | 1 | 1 | 1 | 1 |
| `strength` | strength of the path traced light (0 to 4) | 1 | 1 | 1 | 1 |
| `mirrors` | 0 = the game's reflections instead of ours | 1 | 1 | 1 | 1 |
| `glass` | windows: 1 = our rays, 0 = the game's | 1 | 1 | 1 | 1 |
| `water` | water: 1 = our rays, 2 = every other pixel (faster), 0 = the game's | 1 | 1 | 1 | 1 |
| `wet` | strength of what the water reflects (0 to 15), 1 = as in the game | 1.1 | 1.1 | 1.1 | 1.1 |
| `drown` | darkness of the sun's shadows and relief of the waves on the water (0 to 15), 0 = none | 0.5 | 0.5 | 0.5 | 0.5 |
| `see` | transparency of the water near the camera (0 to 1), 0 = the game's. Setting it to 0 gives FPS back when water fills the screen | 0.22 | 0.22 | 0.22 | 0.22 |
| `look` | for finding a fault: 1 paints the water by what becomes of its shadow | 0 | 0 | 0 | 0 |
| `glints` | our glints of the sun on top of the game's (0 to 15) | 0 | 0 | 0 | 0 |
| `relief` | relief of the surfaces told to the denoiser (0 to 1) | 1 | 1 | 1 | 1 |
| `fog` | strength of our light in the haze (0 to 8) | 1 | 1 | 1 | 1 |

- **Too slow**: go from `max` to `high`, then `normal`. Only then the `light` preset, or a lower resolution.
- **The light flickers in patches**: `cells=128`. If nothing changes, try `cache=0` to know whether the light memory is the cause.
- **Trails, or light that stays after a change**: `restir=0`, then `share=0`, one after the other to know which one is the cause.
- **Picture too sharp or not enough**: see "Sharpness" above.

## If the game crashes

1. Read the end of `game.err`. `device removed` or a lack of video memory: take the `light` preset, or a lower resolution.
2. Check that their original VODKA still works. If it crashes too, the problem does not come from the pack.
3. Update the NVIDIA driver (the person does it themselves).
4. To undo everything: delete the pack's folder, after asking whether they want to keep the save in `data\`. Their VODKA, its settings and its save were never touched. Only the shader cache, which is shared, may have received extra files.

## Source code

GPL-3.0, like VODKA. The complete source code of this version is in `source\`. How it works and how to build it: `pt/README.md` in there.
