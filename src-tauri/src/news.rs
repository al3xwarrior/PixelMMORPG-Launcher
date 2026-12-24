//! The stories on the front page. They aren't signed, unlike everything that is installed: they're
//! only ever shown, as plain text and pictures.
use anyhow::{Context, Result, ensure};
use base64::{Engine, prelude::BASE64_STANDARD};
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

const LIST: &str = "news.json";
const MOST_STORIES: usize = 6;
const LARGEST_LIST: usize = 256 << 10;
const LARGEST_PICTURE: usize = 4 << 20;

#[derive(Clone, Debug, Deserialize)]
struct Paper {
    stories: Vec<Entry>,
}

#[derive(Clone, Debug, Deserialize)]
struct Entry {
    headline: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    date: String,
    #[serde(default)]
    picture: String,
}

#[derive(Debug, Serialize)]
pub struct Story {
    headline: String,
    text: String,
    date: String,
    /// The whole picture, as an address the window can show, or nothing.
    picture: Option<String>,
}

pub struct News {
    /// Where the last ones are kept, for when there's no internet.
    folder: PathBuf,
    address: String,
}

fn read(data: &[u8]) -> Result<Vec<Entry>> {
    let mut paper: Paper = serde_json::from_slice(data).context("news.json can't be read")?;
    paper.stories.truncate(MOST_STORIES);
    paper.stories.retain(|story| !story.headline.trim().is_empty());
    Ok(paper.stories)
}

/// A plain file name, so it can't lead anywhere else on the site or on this computer.
fn plain(name: &str) -> bool {
    let known = |letter: char| letter.is_ascii_alphanumeric() || "-_.".contains(letter);
    !name.is_empty() && name != LIST && !name.starts_with('.') && name.chars().all(known)
}

fn kind(data: &[u8]) -> Option<&'static str> {
    match data {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

impl News {
    pub fn new(folder: PathBuf, address: String) -> News {
        News { folder, address }
    }

    pub fn saved(&self) -> Result<Vec<Story>> {
        let Ok(data) = std::fs::read(self.folder.join(LIST)) else {
            return Ok(vec![]);
        };
        Ok(read(&data)?.into_iter().map(|entry| self.story(entry)).collect())
    }

    fn story(&self, entry: Entry) -> Story {
        let data = plain(&entry.picture)
            .then(|| std::fs::read(self.folder.join(&entry.picture)).ok())
            .flatten();
        let picture = data.and_then(|data| {
            Some(format!(
                "data:{};base64,{}",
                kind(&data)?,
                BASE64_STANDARD.encode(&data)
            ))
        });
        Story {
            headline: entry.headline,
            text: entry.text,
            date: entry.date,
            picture,
        }
    }

    async fn get(&self, client: &reqwest::Client, name: &str, most: usize) -> Result<Vec<u8>> {
        let ask = client
            .get(format!("{}{name}", self.address))
            .timeout(Duration::from_secs(15));
        let mut answer = ask.send().await?.error_for_status()?;
        let mut data = vec![];
        while let Some(piece) = answer.chunk().await? {
            ensure!(data.len() + piece.len() <= most, "{name} is too large");
            data.extend_from_slice(&piece);
        }
        Ok(data)
    }

    /// A picture that is here already isn't fetched again. A new picture needs a new name.
    async fn picture(&self, client: &reqwest::Client, name: &str) -> Result<()> {
        if !plain(name) || self.folder.join(name).exists() {
            return Ok(());
        }
        let data = self.get(client, name, LARGEST_PICTURE).await?;
        ensure!(kind(&data).is_some(), "{name} isn't a PNG, JPEG or WebP picture");
        Ok(std::fs::write(self.folder.join(name), data)?)
    }

    pub async fn fetch(&self, client: &reqwest::Client) -> Result<Vec<Story>> {
        let data = self.get(client, LIST, LARGEST_LIST).await?;
        let entries = read(&data)?;
        std::fs::create_dir_all(&self.folder)?;
        for (entry, got) in entries
            .iter()
            .zip(join_all(entries.iter().map(|entry| self.picture(client, &entry.picture))).await)
        {
            if let Err(err) = got {
                eprintln!("No picture for \"{}\": {err:?}", entry.headline);
            }
        }
        std::fs::write(self.folder.join(LIST), &data)?;
        self.tidy(&entries);
        Ok(entries.into_iter().map(|entry| self.story(entry)).collect())
    }

    /// Yesterday's paper.
    fn tidy(&self, entries: &[Entry]) {
        for file in std::fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = file.file_name();
            if name != LIST && !entries.iter().any(|entry| name == entry.picture.as_str()) {
                let _ = std::fs::remove_file(file.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_stay_in_their_folder() {
        for name in ["skeleton.webp", "Crypt-2.png"] {
            assert!(plain(name), "{name}");
        }
        for name in [
            "",
            "..",
            "../state.json",
            "a/b.png",
            "C:evil.png",
            "a\\b.png",
            "news.json",
            "x.png?y",
        ] {
            assert!(!plain(name), "{name}");
        }
    }

    #[test]
    fn the_last_paper_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        let news = News::new(folder.path().join("news"), String::new());
        assert!(news.saved().unwrap().is_empty());
        std::fs::create_dir(folder.path().join("news")).unwrap();
        let list = r#"{"stories":[{"headline":"One","picture":"a.png"},{"headline":" "},{"headline":"Two","picture":"b.png","more":1}]}"#;
        std::fs::write(folder.path().join("news/news.json"), list).unwrap();
        std::fs::write(folder.path().join("news/a.png"), b"\x89PNG and so on").unwrap();
        std::fs::write(folder.path().join("news/b.png"), b"<script>").unwrap();
        let stories = news.saved().unwrap();
        assert_eq!(stories.len(), 2);
        assert!(
            stories[0]
                .picture
                .as_ref()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        assert!(stories[1].picture.is_none());
    }
}
