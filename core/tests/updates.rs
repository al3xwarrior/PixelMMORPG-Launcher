//! Real releases, from a web server on this computer that can also break things.
use minisign::KeyPair;
use pixel_pack::{About, Build, pack, sign};
use pixel_update::{Launcher, Progress, Release, Step};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Default)]
struct Web {
    folder: PathBuf,
    /// Bytes of the blob sent so far.
    sent: AtomicU64,
    /// Cuts off every other download in the middle.
    flaky: AtomicBool,
    /// Sends nothing more of the blob after this many bytes.
    limit: AtomicU64,
    /// Sends wrong bytes.
    lying: AtomicBool,
    asked: AtomicU64,
}

impl Web {
    async fn open(folder: &Path) -> (Arc<Web>, String) {
        let web = Arc::new(Web {
            folder: folder.into(),
            limit: AtomicU64::new(u64::MAX),
            ..Default::default()
        });
        let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/", door.local_addr().unwrap());
        let shared = web.clone();
        tokio::spawn(async move {
            while let Ok((mut guest, _)) = door.accept().await {
                let web = shared.clone();
                tokio::spawn(async move {
                    let mut heard = vec![];
                    while !heard.ends_with(b"\r\n\r\n") {
                        match guest.read_u8().await {
                            Ok(letter) => heard.push(letter),
                            Err(_) => return,
                        }
                    }
                    let _ = guest
                        .write_all(&web.answer(&String::from_utf8(heard).unwrap().to_lowercase()))
                        .await;
                });
            }
        });
        (web, address)
    }

    fn answer(&self, heard: &str) -> Vec<u8> {
        let path = heard.split(' ').nth(1).unwrap().trim_start_matches('/');
        let Ok(mut data) = std::fs::read(self.folder.join(path)) else {
            return b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_vec();
        };
        let mut status = "200 OK";
        if let Some(range) = heard.split("range: bytes=").nth(1) {
            let (start, end) = range.lines().next().unwrap().split_once('-').unwrap();
            data = data[start.parse().unwrap()..=end.parse::<usize>().unwrap()].to_vec();
            status = "206 Partial Content";
        }
        let mut answer = format!(
            "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            data.len()
        )
        .into_bytes();
        if path.ends_with(".bin") {
            let number = self.asked.fetch_add(1, SeqCst);
            if self.lying.load(SeqCst) {
                data.iter_mut().for_each(|byte| *byte ^= 0x55);
            }
            if self.flaky.load(SeqCst) && number.is_multiple_of(2) {
                data.truncate(data.len() / 2);
            }
            let left = self.limit.load(SeqCst).saturating_sub(self.sent.load(SeqCst));
            data.truncate(left as usize);
            self.sent.fetch_add(data.len() as u64, SeqCst);
        }
        answer.extend(data);
        answer
    }
}

struct World {
    _folder: TempDir,
    root: PathBuf,
    keys: KeyPair,
    web: Arc<Web>,
    address: String,
    launcher: Launcher,
}

/// Data that doesn't compress and is the same every time.
fn noise(seed: u8, size: usize) -> Vec<u8> {
    let mut data = vec![0; size];
    blake3::Hasher::new()
        .update(&[seed])
        .finalize_xof()
        .fill(&mut data);
    data
}

impl World {
    async fn new() -> World {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().to_path_buf();
        std::fs::create_dir_all(root.join("web")).unwrap();
        let keys = KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap();
        let (web, address) = Web::open(&root.join("web")).await;
        let key = minisign_verify::PublicKey::decode(&keys.pk.to_box().unwrap().to_string()).unwrap();
        let launcher = Launcher::new(root.join("game"), format!("{address}game.json"), key, "test");
        World {
            _folder: folder,
            root,
            keys,
            web,
            address,
            launcher,
        }
    }

    /// Makes this the newest release.
    fn publish(&self, version: &str, files: &[(&str, &[u8])]) {
        let from = self.root.join("export").join(version);
        for (path, data) in files {
            let path = from.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, data).unwrap();
        }
        let about = About {
            version: version.into(),
            protocol: 7,
            date: "2026-01-01".into(),
            notes: "New".into(),
            base: format!("{}{version}/", self.address),
        };
        let build = Build {
            platform: "test".into(),
            folder: from,
            launch: files[0].0.into(),
        };
        let release = pack(about, &[build], &self.root.join("web").join(version), 1).unwrap();
        std::fs::write(
            self.root.join("web/game.json"),
            sign(&release, &self.keys.sk).unwrap(),
        )
        .unwrap();
    }

    async fn update(&self) -> anyhow::Result<Release> {
        let release = self.launcher.newest().await?;
        self.launcher.install(&release, false, |_| ()).await?;
        Ok(release)
    }

    fn path(&self, file: &str) -> PathBuf {
        self.root
            .join("game/versions")
            .join(self.launcher.state().current.unwrap().folder)
            .join(file)
    }

    fn sent(&self) -> u64 {
        self.web.sent.swap(0, SeqCst)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn installs_then_fetches_only_what_changed() {
    let world = World::new().await;
    let engine = noise(1, 3_000_000);
    let mut pack = noise(2, 20_000_000);
    world.publish(
        "1",
        &[
            ("Game.exe", &engine),
            ("data/Game.pck", &pack),
            ("empty.txt", b""),
        ],
    );
    let release = world.launcher.newest().await.unwrap();
    assert!(world.launcher.outdated(&release));
    world.update().await.unwrap();
    assert!(!world.launcher.outdated(&release));
    assert_eq!(std::fs::read(world.path("data/Game.pck")).unwrap(), pack);
    assert_eq!(std::fs::read(world.path("empty.txt")).unwrap(), b"");
    assert!(world.sent() > 20_000_000);

    // Something longer in the middle moves everything after it.
    pack.splice(9_000_000..9_000_010, noise(3, 5000));
    world.publish(
        "2",
        &[
            ("Game.exe", &engine),
            ("data/Game.pck", &pack),
            ("empty.txt", b""),
        ],
    );
    world.update().await.unwrap();
    assert_eq!(std::fs::read(world.path("data/Game.pck")).unwrap(), pack);
    assert_eq!(std::fs::read(world.path("Game.exe")).unwrap(), engine);
    let sent = world.sent();
    assert!(sent < 2_000_000, "fetched {sent}");

    // Taken back: the last version is still here.
    world.publish("1", &[("Game.exe", &engine)]);
    let first = Release {
        version: "1".into(),
        ..release
    };
    world.launcher.install(&first, false, |_| ()).await.unwrap();
    assert_eq!(world.sent(), 0);
    let state = world.launcher.state();
    assert_eq!(
        (state.current.unwrap().version, state.previous.unwrap().version),
        ("1".into(), "2".into())
    );

    // Only two versions stay.
    world.publish("3", &[("Game.exe", &noise(9, 1000))]);
    world.update().await.unwrap();
    assert_eq!(
        std::fs::read_dir(world.root.join("game/versions"))
            .unwrap()
            .count(),
        4
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn survives_bad_connections_and_goes_on_where_it_stopped() {
    let world = World::new().await;
    let pack = noise(4, 30_000_000);
    world.publish("1", &[("Game.exe", &pack)]);
    world.web.limit.store(20_000_000, SeqCst);
    assert!(world.update().await.is_err());
    assert!(world.launcher.state().current.is_none());
    let before = world.sent();
    world.web.limit.store(u64::MAX, SeqCst);
    world.web.flaky.store(true, SeqCst);
    let last = std::sync::Mutex::new((0, 0));
    let release = world.launcher.newest().await.unwrap();
    let tell = |now: Progress| {
        if now.step == Step::Downloading {
            assert!(now.done <= now.total);
            *last.lock().unwrap() = (now.done, now.total);
        }
    };
    world.launcher.install(&release, false, tell).await.unwrap();
    assert_eq!(std::fs::read(world.path("Game.exe")).unwrap(), pack);
    let (done, total) = *last.lock().unwrap();
    assert_eq!(done, total);
    assert!(before > 0 && total < 29_000_000, "had to fetch {total} again");
}

#[tokio::test(flavor = "multi_thread")]
async fn repairs_damage() {
    let world = World::new().await;
    let pack = noise(5, 4_000_000);
    world.publish("1", &[("Game.exe", &pack), ("more.txt", b"hello")]);
    let release = world.update().await.unwrap();
    world.sent();
    let mut broken = pack.clone();
    broken[2_000_000] ^= 1;
    std::fs::write(world.path("Game.exe"), &broken).unwrap();
    world.launcher.install(&release, true, |_| ()).await.unwrap();
    assert_eq!(std::fs::read(world.path("Game.exe")).unwrap(), pack);
    assert!(world.sent() < 600_000);
    // A file that's gone is noticed without asking for a repair.
    std::fs::remove_file(world.path("more.txt")).unwrap();
    assert!(world.launcher.outdated(&release));
    world.update().await.unwrap();
    assert_eq!(std::fs::read(world.path("more.txt")).unwrap(), b"hello");
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_what_you_did_not_sign() {
    let world = World::new().await;
    world.publish("1", &[("Game.exe", &noise(6, 100_000))]);
    world.update().await.unwrap();
    let list = world.root.join("web/game.json");
    let good = std::fs::read_to_string(&list).unwrap();
    std::fs::write(
        &list,
        good.replace("\\\"version\\\":\\\"1", "\\\"version\\\":\\\"6"),
    )
    .unwrap();
    assert!(
        world
            .update()
            .await
            .unwrap_err()
            .to_string()
            .contains("signature")
    );

    // Signed list, but someone changed the files it speaks of.
    world.publish("2", &[("Game.exe", &noise(7, 100_000))]);
    world.web.lying.store(true, SeqCst);
    assert!(world.update().await.unwrap_err().to_string().contains("damaged"));
    let index = world.root.join("web/2/test.json");
    std::fs::write(&index, std::fs::read_to_string(&index).unwrap() + " ").unwrap();
    assert!(world.update().await.unwrap_err().to_string().contains("damaged"));
    assert_eq!(world.launcher.state().current.unwrap().version, "1");
}

#[test]
fn a_file_list_cannot_leave_the_folder() {
    for path in [
        "../evil.exe",
        "/evil.exe",
        "C:/evil.exe",
        "a/../../evil.exe",
        "a\\evil.exe",
        "",
    ] {
        let list = format!(
            r#"{{"launch":{0:?},"blob":"b","chunks":[],"files":[{{"path":{0:?},"chunks":[]}}]}}"#,
            path
        );
        assert!(pixel_update::Index::read(list.as_bytes()).is_err(), "{path}");
    }
}
