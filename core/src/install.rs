use crate::download::{self, Span};
use crate::files::Target;
use crate::format::{Index, Release};
use anyhow::{Context, Result, anyhow, ensure};
use futures_util::{StreamExt, TryStreamExt, stream};
use minisign_verify::PublicKey;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

/// The variable the game finds the login in (its Network/Account.gd).
const LOGIN: &str = "PIXEL_LOGIN";
const AT_ONCE: usize = 6;
/// A game that ends with an error within this time didn't start.
const STARTING: Duration = Duration::from_secs(4);

/// The game's folder: `state.json`, and in `versions` a folder and an index for each version. What
/// state.json names is whole. Anything else in there is unfinished or old.
pub struct Launcher {
    root: PathBuf,
    newest: String,
    key: PublicKey,
    platform: String,
    client: reqwest::Client,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct State {
    pub current: Option<Installed>,
    pub previous: Option<Installed>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Installed {
    pub version: String,
    pub protocol: u32,
    /// Of its index. Two versions with the same hash are the same files.
    pub hash: String,
    pub folder: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    /// Looking at what's already here.
    Checking,
    Downloading,
    Finishing,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Progress {
    pub step: Step,
    pub done: u64,
    pub total: u64,
}

impl Launcher {
    /// newest: the address of the newest release's `game.json`.
    pub fn new(root: PathBuf, newest: String, key: PublicKey, platform: &str) -> Launcher {
        Launcher {
            root,
            newest,
            key,
            platform: platform.into(),
            client: download::client(),
        }
    }

    pub fn client(&self) -> &reqwest::Client {
        &self.client
    }

    fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }

    fn index_file(&self, installed: &Installed) -> PathBuf {
        self.versions().join(format!("{}.json", installed.folder))
    }

    fn index(&self, installed: &Installed) -> Result<Index> {
        let data = std::fs::read(self.index_file(installed))?;
        ensure!(crate::hash(&data) == installed.hash, "The file list is damaged");
        Index::read(&data)
    }

    /// What's installed. Nothing, when that can't be read: then it is put together again, from the
    /// files that are still there.
    pub fn state(&self) -> State {
        let mut state: State = std::fs::read(self.root.join("state.json"))
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        let whole = |installed: &Installed| {
            self.index(installed).is_ok_and(|index| {
                let folder = self.versions().join(&installed.folder);
                index.files.iter().all(|file| {
                    std::fs::metadata(folder.join(&file.path))
                        .is_ok_and(|data| data.len() == index.size(file))
                })
            })
        };
        state.current = state.current.filter(whole);
        state.previous = state.previous.filter(whole);
        state
    }

    fn save(&self, state: &State) -> Result<()> {
        write_whole(&self.root.join("state.json"), &serde_json::to_vec_pretty(state)?)
    }

    pub async fn newest(&self) -> Result<Release> {
        Release::read(&download::small(&self.client, &self.newest, 2).await?, &self.key)
    }

    /// Whether this release has other files than the installed game.
    pub fn outdated(&self, release: &Release) -> bool {
        let wanted = release
            .platforms
            .get(&self.platform)
            .map(|platform| &platform.hash);
        self.state().current.map(|installed| installed.hash).as_ref() != wanted
    }

    /// Makes the installed game the same as this release, by fetching only what isn't on this
    /// computer yet. The installed one stays as it is until the new one is whole.
    /// repair: also look for damage in a game that is already on this version.
    pub async fn install(
        &self,
        release: &Release,
        repair: bool,
        tell: impl Fn(Progress) + Send + Sync,
    ) -> Result<()> {
        let platform = release
            .platforms
            .get(&self.platform)
            .ok_or_else(|| anyhow!("There is no game for this kind of computer yet"))?;
        let mut state = self.state();
        let wanted = Installed {
            version: release.version.clone(),
            protocol: release.protocol,
            hash: platform.hash.clone(),
            folder: format!(
                "game-{}",
                platform.hash.get(..16).context("The update list is incomplete")?
            ),
        };
        ensure!(
            wanted.hash.bytes().all(|letter| letter.is_ascii_hexdigit()),
            "The update list is damaged"
        );
        let is_wanted =
            |installed: &Option<Installed>| installed.as_ref().is_some_and(|it| it.hash == wanted.hash);
        // Already here, or the last one, after a release was taken back.
        let here = is_wanted(&state.current) || is_wanted(&state.previous);
        if !here || repair {
            tell(Progress {
                step: Step::Checking,
                done: 0,
                total: 0,
            });
            let data = download::small(
                &self.client,
                &format!("{}{}", release.base, platform.index),
                download::TRIES,
            )
            .await?;
            ensure!(
                crate::hash(&data) == wanted.hash,
                "The file list is damaged. Try again"
            );
            let index = Arc::new(Index::read(&data)?);
            self.build(&wanted, index, &state, &release.base, &tell).await?;
            write_whole(&self.index_file(&wanted), &data)?;
        }
        if is_wanted(&state.current) {
            state.current = Some(wanted);
        } else {
            state.previous = state.current.replace(wanted);
        }
        self.save(&state)?;
        self.tidy(&state);
        Ok(())
    }

    async fn build(
        &self,
        wanted: &Installed,
        index: Arc<Index>,
        state: &State,
        base: &str,
        tell: &(impl Fn(Progress) + Send + Sync),
    ) -> Result<()> {
        let folder = self.versions().join(&wanted.folder);
        let others: Vec<(PathBuf, Index)> = [&state.current, &state.previous]
            .into_iter()
            .flatten()
            .filter(|installed| installed.folder != wanted.folder)
            .filter_map(|installed| {
                Some((
                    self.versions().join(&installed.folder),
                    self.index(installed).ok()?,
                ))
            })
            .collect();
        let list = index.clone();
        let target = blocking(move || {
            let mut target = Target::open(&folder, &list)?;
            for (folder, old) in &others {
                target.copy_from(folder, old, &list)?;
            }
            Ok(target)
        })
        .await?;

        let target = Arc::new(target);
        let spans = download::spans(&index.chunks, target.missing.keys().copied().collect());
        let total: u64 = spans.iter().map(|span| span.end - span.start).sum();
        let done = AtomicI64::new(0);
        let got = |count: i64| {
            let now = done.fetch_add(count, Ordering::Relaxed) + count;
            tell(Progress {
                step: Step::Downloading,
                done: now.max(0) as u64,
                total,
            });
        };
        got(0);
        let url = format!("{base}{}", index.blob);
        stream::iter(spans.into_iter().map(|span| {
            let (index, target, url, got) = (index.clone(), target.clone(), &url, &got);
            async move {
                let data = download::part(&self.client, url, span.start, span.end, got).await?;
                blocking(move || unpack(&span, &data, &index, &target)).await
            }
        }))
        .buffer_unordered(AT_ONCE)
        .try_collect::<()>()
        .await?;

        tell(Progress {
            step: Step::Finishing,
            done: total,
            total,
        });
        let target = Arc::into_inner(target).context("still writing")?;
        blocking(move || target.finish(&index)).await
    }

    /// Removes versions that aren't needed any more. One that is still running stays until next time.
    fn tidy(&self, state: &State) {
        let keep: HashSet<String> = [&state.current, &state.previous]
            .into_iter()
            .flatten()
            .flat_map(|installed| [installed.folder.clone(), format!("{}.json", installed.folder)])
            .collect();
        for entry in std::fs::read_dir(self.versions()).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if keep.contains(&name) || !name.starts_with("game-") {
                continue;
            }
            let _ = if entry.path().is_dir() {
                std::fs::remove_dir_all(entry.path())
            } else {
                std::fs::remove_file(entry.path())
            };
        }
    }

    /// Starts the game, and comes back once it is running. engine: options for Godot.
    /// options: for the game itself. login: the
    /// token to play online with. It isn't an option, since anyone on this computer can see those.
    pub async fn play(&self, engine: &[&str], options: &[String], login: Option<String>) -> Result<()> {
        let installed = self.state().current.context("The game isn't installed yet")?;
        let folder = self.versions().join(&installed.folder);
        let mut command = tokio::process::Command::new(folder.join(self.index(&installed)?.launch));
        command
            .current_dir(&folder)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .env_remove(LOGIN);
        command.args(engine);
        if !options.is_empty() {
            command.arg("--").args(options);
        }
        if let Some(token) = login {
            command.env(LOGIN, token);
        }
        own_programs(command.as_std_mut());
        let mut game = command.spawn().context("Can't start the game. Try Repair")?;
        match tokio::time::timeout(STARTING, game.wait()).await {
            Ok(Ok(ended)) if !ended.success() => Err(anyhow!(if cfg!(windows) {
                "The game closed right away. Open the gear and switch the graphics, or try Repair"
            } else {
                "The game closed right away. Try Repair"
            })),
            _ => Ok(()),
        }
    }
}

/// An AppImage points programs at its own libraries, which others must not use.
pub fn own_programs(command: &mut std::process::Command) {
    if cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some() {
        for name in [
            "LD_LIBRARY_PATH",
            "LD_PRELOAD",
            "GTK_PATH",
            "GTK_EXE_PREFIX",
            "GTK_DATA_PREFIX",
            "GDK_PIXBUF_MODULE_FILE",
            "GIO_MODULE_DIR",
            "GSETTINGS_SCHEMA_DIR",
            "PYTHONHOME",
            "PYTHONPATH",
        ] {
            command.env_remove(name);
        }
    }
}

fn unpack(span: &Span, data: &[u8], index: &Index, target: &Target) -> Result<()> {
    for &number in &span.chunks {
        let chunk = &index.chunks[number];
        let start = (chunk.offset - span.start) as usize;
        let raw = zstd::bulk::decompress(&data[start..start + chunk.packed as usize], chunk.size as usize)
            .context("The download is damaged. Try again")?;
        ensure!(
            crate::hash(&raw) == chunk.hash,
            "The download is damaged. Try again"
        );
        target.write(number, &raw)?;
    }
    Ok(())
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    let result = tokio::task::spawn_blocking(work).await?;
    result.map_err(|err| {
        let full = err
            .chain()
            .filter_map(|cause| cause.downcast_ref::<std::io::Error>());
        if full
            .into_iter()
            .any(|cause| cause.kind() == std::io::ErrorKind::StorageFull)
        {
            return anyhow!("There isn't enough free space on this disk");
        }
        err
    })
}

/// Writes a file so that it's either the old or the new one, never half of it.
fn write_whole(path: &Path, data: &[u8]) -> Result<()> {
    let beside = path.with_extension("new");
    let mut file = std::fs::File::create(&beside)?;
    std::io::Write::write_all(&mut file, data)?;
    file.sync_all()?;
    drop(file);
    Ok(std::fs::rename(&beside, path)?)
}
