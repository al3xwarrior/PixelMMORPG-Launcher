//! Reading and writing pieces of the game's files.
use crate::format::Index;
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

#[cfg(windows)]
fn read_some(file: &File, data: &mut [u8], at: u64) -> std::io::Result<usize> {
    std::os::windows::fs::FileExt::seek_read(file, data, at)
}
#[cfg(unix)]
fn read_some(file: &File, data: &mut [u8], at: u64) -> std::io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(file, data, at)
}
#[cfg(windows)]
fn write_some(file: &File, data: &[u8], at: u64) -> std::io::Result<usize> {
    std::os::windows::fs::FileExt::seek_write(file, data, at)
}
#[cfg(unix)]
fn write_some(file: &File, data: &[u8], at: u64) -> std::io::Result<usize> {
    std::os::unix::fs::FileExt::write_at(file, data, at)
}

fn read_at(file: &File, data: &mut [u8], at: u64) -> std::io::Result<()> {
    let mut done = 0;
    while done < data.len() {
        match read_some(file, &mut data[done..], at + done as u64)? {
            0 => return Err(std::io::ErrorKind::UnexpectedEof.into()),
            count => done += count,
        }
    }
    Ok(())
}

fn write_at(file: &File, data: &[u8], at: u64) -> std::io::Result<()> {
    let mut done = 0;
    while done < data.len() {
        done += write_some(file, &data[done..], at + done as u64)?;
    }
    Ok(())
}

/// Whether this place in a file holds that chunk already.
fn holds(file: &File, at: u64, size: u32, hash: &str, buffer: &mut Vec<u8>) -> bool {
    buffer.resize(size as usize, 0);
    read_at(file, buffer, at).is_ok() && crate::hash(buffer) == hash
}

/// A version of the game while it's being put together.
pub struct Target {
    files: Vec<File>,
    paths: Vec<PathBuf>,
    /// Where each chunk that isn't there yet has to go: (file, position).
    pub missing: HashMap<usize, Vec<(usize, u64)>>,
}

impl Target {
    /// Opens every file at its final size and finds out what's already right. That is how an
    /// interrupted download goes on, and how a damaged game is repaired.
    pub fn open(folder: &Path, index: &Index) -> Result<Target> {
        let mut target = Target {
            files: vec![],
            paths: vec![],
            missing: HashMap::new(),
        };
        let mut buffer = vec![];
        for (number, wanted) in index.files.iter().enumerate() {
            let path = folder.join(&wanted.path);
            std::fs::create_dir_all(path.parent().context("no folder")?)?;
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&path)
                .with_context(|| format!("Can't write {}. Is the game still open?", wanted.path))?;
            let (before, size) = (file.metadata()?.len(), index.size(wanted));
            if before != size {
                file.set_len(size)?;
            }
            for (chunk, at) in index.layout(wanted) {
                let info = &index.chunks[chunk];
                if at >= before || !holds(&file, at, info.size, &info.hash, &mut buffer) {
                    target.missing.entry(chunk).or_default().push((number, at));
                }
            }
            target.files.push(file);
            target.paths.push(path);
        }
        Ok(target)
    }

    /// Takes what it can from another version on this computer.
    pub fn copy_from(&mut self, folder: &Path, old: &Index, index: &Index) -> Result<()> {
        let mut wanted: HashMap<&str, usize> = self
            .missing
            .keys()
            .map(|&chunk| (index.chunks[chunk].hash.as_str(), chunk))
            .collect();
        let mut buffer = vec![];
        for from in &old.files {
            let Ok(file) = File::open(folder.join(&from.path)) else {
                continue;
            };
            for (chunk, at) in old.layout(from) {
                let info = &old.chunks[chunk];
                let Some(&needed) = wanted.get(info.hash.as_str()) else {
                    continue;
                };
                if holds(&file, at, info.size, &info.hash, &mut buffer) {
                    self.write(needed, &buffer)?;
                    self.missing.remove(&needed);
                    wanted.remove(info.hash.as_str());
                }
            }
        }
        Ok(())
    }

    /// Puts a chunk everywhere it belongs. The caller has checked its hash.
    pub fn write(&self, chunk: usize, data: &[u8]) -> Result<()> {
        for &(file, at) in self.missing.get(&chunk).into_iter().flatten() {
            write_at(&self.files[file], data, at)?;
        }
        Ok(())
    }

    /// Makes sure it's all on the disk, so losing power now can't leave half a game that looks whole.
    pub fn finish(self, index: &Index) -> Result<()> {
        for file in &self.files {
            file.sync_all()?;
        }
        drop(self.files);
        #[cfg(unix)]
        for (path, file) in self.paths.iter().zip(&index.files) {
            use std::os::unix::fs::PermissionsExt;
            let mode = if file.exec { 0o755 } else { 0o644 };
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
        }
        #[cfg(not(unix))]
        let _ = (index, self.paths);
        Ok(())
    }
}
