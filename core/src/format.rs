use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, prelude::BASE64_STANDARD};
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path};

/// Goes up when an old launcher couldn't read a new release any more.
pub const FORMAT: u32 = 1;
const LARGEST_CHUNK: u32 = 16 << 20;

/// What `game.json` holds. The signature is over the exact text in `release`.
#[derive(Serialize, Deserialize)]
pub struct Signed {
    pub signature: String,
    pub release: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Release {
    pub format: u32,
    pub version: String,
    /// Endpoint.gd's PROTOCOL. The server only lets in games with the same number.
    pub protocol: u32,
    pub date: String,
    pub notes: String,
    /// Where this release's other files are, ending in a slash. Not "the newest release", which could
    /// become another one halfway.
    pub base: String,
    pub platforms: BTreeMap<String, PlatformRef>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlatformRef {
    pub index: String,
    /// Of the index file, so the signature covers that too, and through it every chunk.
    pub hash: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Index {
    /// The program to start.
    pub launch: String,
    pub blob: String,
    pub chunks: Vec<Chunk>,
    pub files: Vec<GameFile>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chunk {
    #[serde(rename = "h")]
    pub hash: String,
    /// Where it is in the blob, and its size there.
    #[serde(rename = "o")]
    pub offset: u64,
    #[serde(rename = "p")]
    pub packed: u32,
    #[serde(rename = "s")]
    pub size: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameFile {
    /// With forward slashes, from the game's folder.
    pub path: String,
    #[serde(default)]
    pub exec: bool,
    /// Numbers in `Index::chunks`, in order.
    pub chunks: Vec<u32>,
}

pub fn hash(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

/// Reads a public key as Tauri writes it: a minisign key file, in base64.
pub fn public_key(text: &str) -> Result<PublicKey> {
    let file = String::from_utf8(BASE64_STANDARD.decode(text.trim())?)?;
    Ok(PublicKey::decode(&file)?)
}

impl Release {
    pub fn read(data: &[u8], key: &PublicKey) -> Result<Release> {
        let signed: Signed = serde_json::from_slice(data).context("The update list can't be read")?;
        let signature = Signature::decode(&signed.signature).context("The update list isn't signed")?;
        key.verify(signed.release.as_bytes(), &signature, false)
            .context("The update list has the wrong signature")?;
        // The number first: the rest of a newer format may look different.
        #[derive(Deserialize)]
        struct Only {
            format: u32,
        }
        let Only { format } = serde_json::from_str(&signed.release)?;
        ensure!(
            format == FORMAT,
            "This launcher is too old for the newest game. Get the new launcher."
        );
        let release: Release = serde_json::from_str(&signed.release)?;
        ensure!(release.base.ends_with('/'), "The update list has a wrong address");
        Ok(release)
    }
}

impl Index {
    pub fn read(data: &[u8]) -> Result<Index> {
        let index: Index = serde_json::from_slice(data).context("The file list can't be read")?;
        index.check()?;
        Ok(index)
    }

    /// It is signed, but a mistake while packing must not write outside the game's folder either.
    fn check(&self) -> Result<()> {
        let mut seen = HashSet::new();
        for file in &self.files {
            let plain = Path::new(&file.path)
                .components()
                .all(|part| matches!(part, Component::Normal(_)));
            if !plain || file.path.is_empty() || file.path.contains(['\\', ':']) {
                bail!("The file list has a wrong path: {}", file.path);
            }
            ensure!(
                seen.insert(file.path.to_lowercase()),
                "The file list has {} twice",
                file.path
            );
            let known = file.chunks.iter().all(|&at| (at as usize) < self.chunks.len());
            ensure!(known, "The file list is incomplete");
        }
        ensure!(
            self.chunks.iter().all(|chunk| chunk.size <= LARGEST_CHUNK),
            "A chunk is too large"
        );
        ensure!(
            self.files.iter().any(|file| file.path == self.launch),
            "The file list has no game in it"
        );
        Ok(())
    }

    pub fn size(&self, file: &GameFile) -> u64 {
        file.chunks
            .iter()
            .map(|&at| self.chunks[at as usize].size as u64)
            .sum()
    }

    /// Every chunk of a file, with where it starts.
    pub fn layout<'a>(&'a self, file: &'a GameFile) -> impl Iterator<Item = (usize, u64)> + 'a {
        file.chunks.iter().scan(0, |at, &chunk| {
            let start = *at;
            *at += self.chunks[chunk as usize].size as u64;
            Some((chunk as usize, start))
        })
    }
}
