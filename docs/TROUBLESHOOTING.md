# Troubleshooting

## Path tracing does not start

1. Press **F1**: the menu says why when the light cannot be VIPT's.
2. In F10: Upscaler = **DLSS**, Ray Reconstruction = **on**.
3. vodka-continued and Tequila: use the **Legacy** or **Classic** renderer, not Native. In the launcher of vodka-continued: Settings, Graphics, Renderer.
4. "This build's own path tracing is on": vodka-continued 1.1.4 and later has path tracing of its own, made from an older VIPT. Turn it off in its launcher (Settings, Graphics, Experimental), then start again.
5. F1 names a switch such as `LARP_LEAN_SHADERS` or `LARP_PROMOTE_BINDINGS`: your build was started with it. Take it out where you set it, then start again.
6. Give the first start time: the build prepares its shaders and VIPT its own.
7. "Needs a card with 12 GB": pick a lower DLSS mode.
8. Compare the version of your build with [Compatibility](COMPATIBILITY.md).
9. Still nothing: `mods\VIPT\log.txt` tells what the mod found.

If F1 opens nothing, look at the renderer first: VIPT does not start in the **Native** renderer of vodka-continued, and F1 stays closed there. Choose **Legacy** in its launcher (**Classic** with Tequila). If the renderer is right, the mod was not loaded: run **Install VIPT.cmd** again, on the folder that holds the `.exe` you really start.

## The installer stops

It changes nothing when it stops, and says why.

- **The game is running:** close it.
- **A file of that name is there already:** `vipt.dll` or `winmm.dll` belongs to something else. Keep that file, and install VIPT into a clean copy of the build.
- **VIPT is built in:** the folder is a 0.3.x version. Use an original build.
- **Another version of the build:** you can go on. It may work, or the game may keep its own light.

## Is it VIPT?

F4 turns the path tracing off at once. If the problem stays, close the game, use **Remove VIPT.cmd** and look again: on larp-more-better, F4 alone does not bring everything back until a restart.

## Coming from 0.3.x

0.3.x was a whole build with a launcher, and played on **its own copy of your save**, in `data\7952987A` inside its folder. The mod has no save of its own: it uses the one of the build it is put into. The installer copies no save.

1. Keep the old folder for now.
2. Install the mod into an original build and look at your progress there.
3. If your latest progress is only in the old folder, close everything, back up both saves, then bring the old one over the way your build imports a save.
4. Delete the old folder once the right save loads.

## Update and remove

Close the game first. To update, run **Install VIPT.cmd** of the new zip on the same folder. **Remove VIPT.cmd** takes out VIPT's files and leaves `mods\VIPT\settings.txt`, so that your settings are there if you come back. Delete `mods\VIPT` to forget them too.

## Reporting a problem

Open an [issue](https://github.com/noasden/VIPT/issues/new/choose) with:

- the version of VIPT, the build and its version;
- the card, its memory and the driver;
- the resolution, the DLSS mode, the profile, frame generation on or off;
- the place, the time of day and the weather;
- one picture with F4 on and one with F4 off, from the same spot;
- `mods\VIPT\log.txt`. Read it before you post it: it can contain folder names of your PC.

Never post files of the game, nor your save.
