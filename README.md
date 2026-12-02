# Zoggers

A portrait, touch-first 2D arcade game built with Godot 4. Catch the falling
orbs by tapping or dragging horizontally. Three missed orbs end the run.

## Run

Open this folder in Godot 4.x and press **Run Project**. The game uses only
built-in drawing and GDScript, so there are no imported assets or third-party
gameplay dependencies.

For headless validation, run:

```sh
godot --headless --path . --editor --quit
```

## Android export

Install the matching Godot 4 export templates, Android SDK command-line tools,
and a supported JDK. In Godot, configure the Android SDK paths under **Editor
Settings → Export → Android**, then add an Android export preset under
**Project → Export**. Keep signing keys and generated APK/AAB files out of Git.

The project is configured for portrait play and the Compatibility renderer,
which targets broad mobile GPU support. Godot was chosen over Bevy because it
offers a faster editor-driven 2D workflow and a more direct Android export
path; Bevy can be lean and fast at runtime, but requires more Rust-side setup
for this small game.

## Amp orb setup

`.agents/setup` checks for Godot 4 in a fresh orb. Install Godot 4 and Android
export tools in the orb before running the headless validation or Android
export steps above.
