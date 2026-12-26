# How it works

## When it opens

1. It looks for a newer launcher (`latest.json` in this repo's newest release). If there is one, it installs that and restarts.
2. Meanwhile it fetches `game.json` from the newest release in `PixelMMORPG-Releases`.
3. An installed game that is out of date is updated. A new player presses **Install**.
4. **Play online** starts the game and closes the launcher. If the game closes with an error within four seconds, the launcher stays and says so.

Without internet, or when GitHub is down, you can still play the version you have. The front page is the last one it got.

**Play offline** starts the game with `--offline-profile`, a character that only exists on this computer. The first time, the launcher explains that.

**Check for updates** in the gear does steps 1 to 3 again without reopening the launcher, and says so if there was nothing new.

On Windows the gear can switch the game from Vulkan to DirectX 12 (`--rendering-driver d3d12`), for PCs where Vulkan doesn't work. It counts for online and offline.

The paper is thrown while all this is going on, so it costs no time. A click or a key skips it, and the gear can turn it off.

## Logging in

`src-tauri/src/login.rs`. The press pass on the front page shows who you are.

1. **Log in with Discord** opens the website in the browser, and the launcher waits on a port of this computer.
2. The browser comes back with a code. Only this launcher can trade it for a login, since it also needs a secret that never left it.
3. **Play online** starts the game with the login in the variable `PIXEL_LOGIN`. The game removes the variable as soon as it has read it, and never writes the login down.

A login lasts 90 days. When the launcher opens it asks the website whether it still works. Without internet it keeps it. **Log out** ends it on the website too. **Play offline** starts the game without it.

Someone who isn't on the whitelist reads that in the browser. The launcher doesn't hear about it and keeps waiting until they cancel, or for ten minutes.

## A release

| File | What |
| --- | --- |
| `game.json` | Version, protocol, what's new, and the hash of each index. Signed |
| `windows-x86_64.json` and so on | An index: the game's files on that system, and the chunks they are made of |
| `game.bin` | Every chunk, compressed. Shared, since the systems have most of their data in common |

Files are cut into chunks of about 128 KB, at places that depend on what's in them. So when something in the middle of the `.pck` changes, only the chunks around it are new, even though everything after it moved. The launcher asks for just those parts of `game.bin`.

## On the player's computer

`game` in the launcher's own folder: `%LOCALAPPDATA%\com.pixelmmorpg.launcher` on Windows, `~/Library/Application Support/com.pixelmmorpg.launcher` on a Mac, `~/.local/share/com.pixelmmorpg.launcher` on Linux.

- `versions/game-…`: one folder for each version. The last one is kept, so taking a release back needs no download.
- `login.json`: the login. Anyone who has this file can play as you.
- `news`: the last front page and its pictures.
- `state.json`: which one is current. It changes only once the new version is whole, so an update that is interrupted harms nothing, and goes on where it stopped.

Uninstalling the launcher on Windows removes the game and the login too. The game's settings and the offline character stay.

## Trust

The launcher has a public key built in. It only installs what was signed with the private half: `game.json` directly, and through the hashes in it every index and chunk. Someone who gets into the releases repo can't make launchers install something else. The news isn't signed, so they could change that; it is only ever shown, as plain text and pictures. Someone with the signing key and either repo can, so keep the key safe.
