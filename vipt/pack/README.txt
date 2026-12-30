VIPT @VERSION@ - Path Traced Global Illumination Mod for GTA VI on PC

WHAT IT NEEDS
  Windows 10 or 11, an NVIDIA RTX card with 8 GB or more, and the game
  already running in one of these builds, not modified:
    VODKA 0.9.2
    vodka-continued 1.1.5, with the Legacy renderer
    Tequila 1.0.0, with the Classic renderer
    larp-more-better 0.9.1
  In the build's settings (F10): Upscaler = DLSS, Ray Reconstruction = on.
  Another version may work: the installer says so and asks first.
  The Native renderers of vodka-continued and Tequila are another program
  inside: VIPT does not work there. A new install of vodka-continued starts
  on Native: choose Legacy in its launcher.

INSTALL
  1. Extract this zip anywhere, and close the game.
  2. Start "Install VIPT.cmd" and pick your build's folder, the one with
     vodka.exe, vodka-continued.exe, tequila.exe or larp.exe in it.
     Or drop that folder on "Install VIPT.cmd".
  3. Start your build as you always do. Check DLSS and Ray Reconstruction
     in F10, then press F1. Start with the Normal profile.
  One extraction does for all your builds: do step 2 once for each.

  If the installer says that a file is there already, it belongs to another
  mod: keep it, and use a clean copy of the build.

COMING FROM 0.3.x
  Use an original build, not the old VIPT folder. The old version played on
  its own copy of your save (data\7952987A in its folder), and that copy is
  not brought over. Back up both saves, and see that your progress loads in
  the new one, before you delete anything. More on this:
  https://github.com/noasden/VIPT/blob/main/docs/TROUBLESHOOTING.md

IN THE GAME
  F1   the VIPT menu: on and off, profile (Light, Normal, High, Max)
  F2   both pictures side by side
  F4   path tracing on and off
  F10  the build's own settings (DLSS, Ray Reconstruction, frame generation)
  When path tracing cannot run, the F1 menu says why, and the picture is the
  game's own. The first start with a build takes longer.
  If F1 names a switch such as LARP_LEAN_SHADERS or LARP_PROMOTE_BINDINGS,
  your build was started with it, and VIPT cannot work that way: take the
  switch out where you set it (your launcher, or the file that starts the
  build) and start again.
  Path Traced Shadows in F1, off: the sun's shadows are the game's again.

SETTINGS AND SPEED
  VIPT changes none of the build's settings. Frame generation is the build's
  own: whether it works depends on the build and the card, and it was not
  tested on every build.
  Path tracing is heavy. For more speed: the Light profile, or a lower DLSS
  mode. DLSS Quality keeps finer shadows than Balanced.
  Leave the game's own ray tracing options off ultra: on an 8 GB card, all of
  them on ultra halved the frame rate.

VIDEO MEMORY
  1440p and 3440 x 1440 with DLSS Quality, and 4K with DLSS Performance, are
  meant for 8 GB cards, where the memory is then nearly full. DLAA at 1440p
  and 4K with DLSS Balanced or Quality need 12 GB: with less, the game keeps
  its own light there, and the F1 menu says so.

UPDATE
  Close the game and do the same with the new zip. Your VIPT settings stay.

REMOVE
  Close the game and start "Remove VIPT.cmd", or drop the build's folder on
  it. Your VIPT settings stay in mods\VIPT: delete that folder to forget them.

WHAT IT PUTS INTO A BUILD
  mods\vipt.dll    the mod
  mods\VIPT\       its settings and its log
  winmm.dll        only for Tequila (beside tequila.exe) and larp-more-better
                   (in mods), which open the graphics card before they load
                   their mods; it hands everything on to Windows' own
  Nothing of the build, of its settings, of the game or of your saves is
  changed.

IF SOMETHING IS WRONG
  Press F4. If the problem stays, remove VIPT and start the build again: if it
  is still there, it is not VIPT's. (On larp-more-better, F4 alone does not
  bring everything back until a restart.)
  mods\VIPT\log.txt tells what the mod did.
  Known issues, help and reports: https://github.com/noasden/VIPT

LICENSE
  GPL-3.0, see LICENSE.txt. The source is a zip of its own, beside this one.
  VIPT began inside VODKA (GPL-3.0): thanks to its authors, to those of the
  other builds, and to everyone who tested. No file of the game or of a build
  is included.
