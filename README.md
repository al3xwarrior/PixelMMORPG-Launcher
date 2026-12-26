# Veywind launcher

Installs the game, keeps it and itself up to date, and starts it. Windows, macOS and Linux. [Tauri](https://tauri.app): Rust, with a small Svelte window.

| Folder | What |
| --- | --- |
| `core` | Installing, updating, repairing and starting the game. No window |
| `pack` | Turns exported games into a signed release |
| `src-tauri` | The program and its settings |
| `src` | What the window shows |
| `art` | Makes the table and the pictures from the game's own models |

- [Docs/How it works.md](Docs/How%20it%20works.md)
- Setting it up and releasing: `Docs/Launcher.md` in the game's repo

## Working on it

Needs Node 24, Rust and, on Linux, `libwebkit2gtk-4.1-dev`, `librsvg2-dev` and `patchelf`.

```
npm install
npm run tauri dev
```

A development build never updates itself. It reads five settings from the environment, to try releases from somewhere else: `PIXEL_NEWEST` (address of a `game.json`), `PIXEL_KEY` (the public key it is signed with), `PIXEL_NEWS` (address of a folder with a `news.json`), `PIXEL_FOLDER` (where to install) and `PIXEL_SITE` (the website to log in to, such as `http://127.0.0.1:5173` with the backend's Run Local).

Checks: `cargo test --workspace` and `npm run check`.

The font is [GeoFont](https://github.com/Xetheon/GeoFont) by Xetheon, under the SIL Open Font License (`public/GeoFont-license.txt`). The game uses the same one.
