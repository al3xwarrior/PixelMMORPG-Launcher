//! Packs exported games into the files of one release.
use anyhow::{Context, Result, ensure};
use base64::{Engine, prelude::BASE64_STANDARD};
use pixel_update::{Chunk, FORMAT, GameFile, Index, PlatformRef, Release, Signed, hash};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Smaller chunks make smaller patches but longer lists.
const SMALL: usize = 32 << 10;
const USUAL: usize = 128 << 10;
const LARGE: usize = 512 << 10;
const BLOB: &str = "game.bin";
/// GitHub takes files under 2 GiB.
const LARGEST_BLOB: usize = (2 << 30) - 1;

/// One exported game: the folder, and the program in it to start.
pub struct Build {
    pub platform: String,
    pub folder: PathBuf,
    pub launch: String,
}

pub struct About {
    pub version: String,
    pub protocol: u32,
    pub date: String,
    pub notes: String,
    pub base: String,
}

fn list(folder: &Path, inside: &str, found: &mut Vec<String>) -> Result<()> {
    for entry in std::fs::read_dir(folder.join(inside))? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .ok()
            .context("a file has a strange name")?;
        let path = if inside.is_empty() {
            name
        } else {
            format!("{inside}/{name}")
        };
        let kind = entry.file_type()?;
        ensure!(!kind.is_symlink(), "{path} is a link, which releases can't hold");
        if kind.is_dir() {
            list(folder, &path, found)?
        } else {
            found.push(path)
        }
    }
    Ok(())
}

/// Packs every chunk, on all cores.
fn squeeze(chunks: &[&[u8]], level: i32) -> Result<Vec<Vec<u8>>> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<Result<Vec<u8>, String>>> = Mutex::new(vec![Ok(vec![]); chunks.len()]);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |count| count.get()) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(chunk) = chunks.get(at) else { break };
                    let packed = zstd::bulk::compress(chunk, level).map_err(|err| err.to_string());
                    done.lock().unwrap()[at] = packed;
                }
            });
        }
    });
    done.into_inner()
        .unwrap()
        .into_iter()
        .map(|packed| packed.map_err(anyhow::Error::msg))
        .collect()
}

/// Writes the blob and the indexes to `out`, and returns what to sign.
pub fn pack(about: About, builds: &[Build], out: &Path, level: i32) -> Result<Release> {
    std::fs::create_dir_all(out)?;
    let mut read = vec![];
    for build in builds {
        let mut paths = vec![];
        list(&build.folder, "", &mut paths)
            .with_context(|| format!("Can't read {}", build.folder.display()))?;
        paths.sort();
        ensure!(
            paths.contains(&build.launch),
            "{} has no {}",
            build.folder.display(),
            build.launch
        );
        for path in paths {
            let data = std::fs::read(build.folder.join(&path))?;
            read.push((build, path, data));
        }
    }
    // The platforms share most of their data, so each chunk goes in once.
    let mut known: HashMap<String, usize> = HashMap::new();
    let mut unique: Vec<(String, &[u8])> = vec![];
    let mut files: BTreeMap<&str, Vec<(&str, Vec<usize>)>> = BTreeMap::new();
    for (build, path, data) in &read {
        let mut parts = vec![];
        for cut in fastcdc::v2020::FastCDC::new(data, SMALL as _, USUAL as _, LARGE as _) {
            let part = &data[cut.offset..cut.offset + cut.length];
            let name = hash(part);
            parts.push(*known.entry(name.clone()).or_insert_with(|| {
                unique.push((name, part));
                unique.len() - 1
            }));
        }
        files.entry(&build.platform).or_default().push((path, parts));
    }
    let packed = squeeze(&unique.iter().map(|(_, data)| *data).collect::<Vec<_>>(), level)?;
    let mut blob = vec![];
    let mut chunks = vec![];
    for ((name, raw), packed) in unique.iter().zip(&packed) {
        chunks.push(Chunk {
            hash: name.clone(),
            offset: blob.len() as u64,
            packed: packed.len() as u32,
            size: raw.len() as u32,
        });
        blob.extend_from_slice(packed);
    }
    ensure!(blob.len() <= LARGEST_BLOB, "The release is too large for GitHub");
    std::fs::write(out.join(BLOB), &blob)?;

    let mut platforms = BTreeMap::new();
    for build in builds {
        // Only this platform's chunks, renumbered.
        let mut numbers: HashMap<usize, u32> = HashMap::new();
        let mut own = vec![];
        let listed = files[build.platform.as_str()]
            .iter()
            .map(|(path, parts)| GameFile {
                path: path.to_string(),
                exec: *path == build.launch,
                chunks: parts
                    .iter()
                    .map(|&part| {
                        *numbers.entry(part).or_insert_with(|| {
                            own.push(chunks[part].clone());
                            own.len() as u32 - 1
                        })
                    })
                    .collect(),
            })
            .collect();
        let index = Index {
            launch: build.launch.clone(),
            blob: BLOB.into(),
            chunks: own,
            files: listed,
        };
        let data = serde_json::to_vec(&index)?;
        Index::read(&data)?;
        let name = format!("{}.json", build.platform);
        std::fs::write(out.join(&name), &data)?;
        platforms.insert(
            build.platform.clone(),
            PlatformRef {
                index: name,
                hash: hash(&data),
            },
        );
    }
    Ok(Release {
        format: FORMAT,
        version: about.version,
        protocol: about.protocol,
        date: about.date,
        notes: about.notes,
        base: about.base,
        platforms,
    })
}

/// Reads a private key as Tauri writes it: a minisign key file, in base64.
pub fn secret_key(text: &str, password: &str) -> Result<minisign::SecretKey> {
    let file = String::from_utf8(BASE64_STANDARD.decode(text.trim())?)?;
    let key = minisign::SecretKeyBox::from_string(&file)?.into_secret_key(Some(password.into()));
    key.context("The signing key doesn't open with this password")
}

/// The finished `game.json`.
pub fn sign(release: &Release, key: &minisign::SecretKey) -> Result<Vec<u8>> {
    let release = serde_json::to_string(release)?;
    let signature = minisign::sign(None, key, release.as_bytes(), None, None)?.into_string();
    Ok(serde_json::to_vec(&Signed { signature, release })?)
}
