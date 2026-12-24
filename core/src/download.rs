use crate::format::Chunk;
use anyhow::{Context, Result, anyhow, ensure};
use futures_util::StreamExt;
use reqwest::{Client, StatusCode, header};
use std::time::Duration;

pub const TRIES: u32 = 5;
/// One request fetches chunks that are near each other, up to this much.
const LARGEST: u64 = 8 << 20;
/// Fetching this much for nothing is quicker than another request.
const GAP: u64 = 128 << 10;

pub fn client() -> Client {
    Client::builder()
        .user_agent(concat!("PixelMMORPG-Launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        // For each read, not the whole download: slow internet is fine, a dead connection isn't.
        .read_timeout(Duration::from_secs(20))
        .build()
        .expect("the HTTP client's settings are fixed")
}

/// A stretch of the blob, and the chunks to take out of it.
#[derive(Debug, PartialEq)]
pub struct Span {
    pub start: u64,
    pub end: u64,
    pub chunks: Vec<usize>,
}

pub fn spans(chunks: &[Chunk], mut wanted: Vec<usize>) -> Vec<Span> {
    wanted.sort_by_key(|&at| chunks[at].offset);
    let mut found: Vec<Span> = vec![];
    for at in wanted {
        let (start, end) = (chunks[at].offset, chunks[at].offset + chunks[at].packed as u64);
        match found.last_mut() {
            Some(last) if start <= last.end + GAP && end - last.start <= LARGEST => {
                last.end = last.end.max(end);
                last.chunks.push(at);
            }
            _ => found.push(Span {
                start,
                end,
                chunks: vec![at],
            }),
        }
    }
    found
}

/// A small file, whole. Someone without internet waits for every try, so not everything gets as many.
pub async fn small(client: &Client, url: &str, tries: u32) -> Result<Vec<u8>> {
    retry(tries, || async {
        let answer = client
            .get(url)
            .timeout(Duration::from_secs(if tries == TRIES { 30 } else { 8 }))
            .send()
            .await?;
        Ok(answer.error_for_status()?.bytes().await?.to_vec())
    })
    .await
}

/// Part of a file. `got` hears about every piece, and with a negative number when it starts over.
pub async fn part(
    client: &Client,
    url: &str,
    start: u64,
    end: u64,
    got: &(dyn Fn(i64) + Sync),
) -> Result<Vec<u8>> {
    let size = (end - start) as usize;
    retry(TRIES, || async {
        let mut data = Vec::with_capacity(size);
        let result = async {
            let range = format!("bytes={start}-{}", end - 1);
            let answer = client
                .get(url)
                .header(header::RANGE, range)
                .send()
                .await?
                .error_for_status()?;
            ensure!(
                answer.status() == StatusCode::PARTIAL_CONTENT,
                "The server can't send parts of a file"
            );
            let mut stream = answer.bytes_stream();
            while let Some(piece) = stream.next().await {
                let piece = piece?;
                ensure!(data.len() + piece.len() <= size, "The server sent too much");
                data.extend_from_slice(&piece);
                got(piece.len() as i64);
            }
            ensure!(data.len() == size, "The download stopped early");
            Ok(())
        }
        .await;
        if let Err(problem) = result {
            got(-(data.len() as i64));
            return Err(problem);
        }
        Ok(data)
    })
    .await
}

async fn retry<T, F: Future<Output = Result<T>>>(tries: u32, mut attempt: impl FnMut() -> F) -> Result<T> {
    let mut problem = anyhow!("never tried");
    for number in 0..tries {
        if number > 0 {
            tokio::time::sleep(Duration::from_millis(400 << number)).await;
        }
        match attempt().await {
            Ok(value) => return Ok(value),
            Err(err) => {
                // It isn't there. Asking again won't change that.
                let gone = err
                    .downcast_ref::<reqwest::Error>()
                    .and_then(|err| err.status())
                    .is_some_and(|status| status == StatusCode::NOT_FOUND);
                problem = err;
                if gone {
                    break;
                }
            }
        }
    }
    Err(problem).context("Can't download. Check your internet connection")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_share_a_request() {
        let chunk = |offset, packed| Chunk {
            hash: String::new(),
            offset,
            packed,
            size: 0,
        };
        let far = 100 << 20;
        let chunks = [
            chunk(0, 1000),
            chunk(far, 10),
            chunk(1000, 1000),
            chunk(2500, 10),
            chunk(far + 10, 8 << 20),
        ];
        let found = spans(&chunks, vec![4, 3, 2, 1, 0]);
        assert_eq!(found.len(), 3);
        assert_eq!(
            found[0],
            Span {
                start: 0,
                end: 2510,
                chunks: vec![0, 2, 3]
            }
        );
        assert_eq!(found[1].chunks, [1]);
        assert_eq!(found[2].chunks, [4]);
    }
}
