VODKA PATH TRACING 0.3.3 (made on VODKA 0.9.2)

Replaces the game's lighting with path tracing: sun, shadows, lamps,
bounced light, reflections, glass and water.

YOU NEED
- The game already running on your PC with VODKA 0.9.2 or 0.9.1. The game is
  NOT included.
- An NVIDIA RTX card with 8 GB or more, driver 580 or newer recommended.
- About 1 GB of free space. An internet connection the first time, if your
  VODKA does not have Ray Reconstruction yet.

PLAY (no AI assistant needed)
1. Extract the whole zip into a normal folder, for example
   D:\VODKA-PathTracing. Not inside the game's folder or VODKA's folder.
2. Save your game and close VODKA.
3. Double-click Play.cmd.
   It finds your game, your save, your shaders and your key bindings by
   itself. If something is missing, it asks you to choose it.
   Then it asks 3 questions: just press Enter for the recommended answer.
   A few files belong to NVIDIA, Microsoft and SDL and are not in the zip. It
   copies them from your VODKA. What your VODKA does not have, it offers to
   download from their makers (up to 140 MB, checked after download).
4. If the game waits on the title screen, press F on the keyboard.
5. Load your save and wait one minute before judging the picture.

Next time: double-click Play.cmd and press Enter.

YOU HAVE AN OLDER VERSION OF THIS PACK
Close the game. Open the folder of this zip, select everything in it, and copy
it into your old folder, replacing the files. Your progress in the pack, your
choices and your settings stay. You can then delete the old programs in
"versions", and the old "vodka-0.9.1" folder if there is one.
In a new folder instead, it starts from your normal VODKA's save.

WHICH PICTURE
1440p: DLSS Quality. 4K: DLSS Performance. Those are the recommended ones.
DLAA at 1440p, and DLSS Quality or Balanced at 4K, are for cards with 12 GB or
more: far fewer FPS, high VRAM and RAM usage.

KEYS
F1 = path tracing menu: is it on, FPS, video memory, all the keys, the four
     profiles (they change at once), and a button that restarts the game in
     DLSS Performance, Balanced, Quality or DLAA, with the pack's VODKA
     settings (Optimised: more FPS) or your own (to compare). SAVE YOUR
     GAME before you restart.
F3 = path tracing on / off
F2 = split screen: original on the left, path tracing on the right
F10 = VODKA's own settings. The last tab, Path tracing, has what F1 has, works
     with a controller, and lists the VODKA settings the path tracing forces,
     switches off or replaces, with the reason.

YOUR FILES ARE SAFE
This pack plays on a COPY of your save, in its "data" folder. Your VODKA,
its settings, your original save and the game are never changed.
Your graphics settings are saved in "settings-backup" before the pack uses
its own. To get yours back: F1, VODKA settings, Your own, Restart. Or
Play.cmd, then S. That is only to compare: path tracing goes over the light
settings either way, and high ones cost FPS and video memory for nothing.
What you do in the game with this pack stays in the pack's save.
To remove everything: delete the pack's folder.

"Check only.cmd" shows what it found and what it would change.
It writes nothing and starts nothing.

IF SOMETHING IS WRONG
- F1 does nothing: you started your normal VODKA. Start it with Play.cmd.
- Too slow: F1, then the Light profile, or Picture: Balanced or Performance.
  F3 turns the path tracing off.
- F1 says "Paused": the line under it says why. Most often the upscaler is no
  longer DLSS, or a larger picture was chosen in F10 instead of F1.
- Grainy picture: F10, Graphics, "Sharpness" off (at once), or
  "Texture sharpness" on soft (next start).
- The first start of a new version loads longer, then freezes for 3 to 5
  seconds: that is normal, your card prepares its shaders. Only once.
- Every start is very long: your compiled shaders were not found.
  Play.cmd offers to choose VODKA's cache folder.
- It closes by itself: the last lines of the log are shown in the window.
  Check that your normal VODKA still starts.
- Windows may warn you because vodka.exe is not signed. It is up to you.
  The full source code is in the "source" folder.

WHAT VODKA'S SETTINGS DO WHILE PATH TRACING IS ON
- Replaced: Global illumination, Local light shadows, ray traced shadows,
  most of Reflections, and Ray Reconstruction (always on). Raising them costs
  FPS and changes little or nothing.
- Still yours: HDR, FPS limit, sharpness, textures, draw distance, crowd,
  traffic, screen effects, controls. Heavier scenes also cost the path tracing.
- F3 off: every setting counts again, with the values this pack has set.
The full table is in FOR-YOUR-AI-ASSISTANT.md, "The settings".

WITH AN AI ASSISTANT (Claude Code, Codex...)
Open this folder with it and say:
"Read FOR-YOUR-AI-ASSISTANT.md and install this for me."

This is an unofficial version of VODKA, made by neither VODKA's authors nor the
game's. Please do not report its problems to them.
License: GPL-3.0, like VODKA (LICENSE and licenses\, in vodka-0.9.2).
