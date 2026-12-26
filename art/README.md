# The launcher's pictures

Drawn from the game's own models, so they can be made again when those change. The mug, coins, cloth and table top are built in `Table.gd`.

From the `Game` folder, with Godot 4.8 and any empty folder for `OUT`:

```
godot --path . --windowed -s ../Launcher/art/Table.gd -- OUT
godot --path . --windowed --resolution 1280x900 -s ../Launcher/art/Photo.gd -- OUT
python ../Launcher/art/finish.py OUT
```

The results are in `src/art`. The logo (`src/logo`) and every icon in `src-tauri` come from `Models/Logo/draw.py`, which copies them here. Don't use `npx tauri icon`: the small ones are drawn by themselves, and it would blur them.
