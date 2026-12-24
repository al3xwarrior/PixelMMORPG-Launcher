//! pixel-pack --version V --date YYYY-MM-DD --protocol N --notes FILE --base URL --config tauri.conf.json --out FOLDER
//!            PLATFORM=FOLDER=PROGRAM...
//! The key comes from TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD.
use anyhow::{Context, Result, bail, ensure};
use pixel_pack::{About, Build, pack, secret_key, sign};
use pixel_update::{Release, public_key};
use std::collections::HashMap;
use std::path::Path;

fn main() -> Result<()> {
    let mut options = HashMap::new();
    let mut builds = vec![];
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if let Some(name) = arg.strip_prefix("--") {
            options.insert(
                name.to_string(),
                args.next().with_context(|| format!("{arg} needs a value"))?,
            );
        } else {
            let parts: Vec<&str> = arg.split('=').collect();
            let [platform, folder, launch] = parts[..] else {
                bail!("Expected PLATFORM=FOLDER=PROGRAM: {arg}")
            };
            builds.push(Build {
                platform: platform.into(),
                folder: folder.into(),
                launch: launch.into(),
            });
        }
    }
    let option = |name: &str| {
        options
            .get(name)
            .cloned()
            .with_context(|| format!("--{name} is missing"))
    };
    ensure!(!builds.is_empty(), "Nothing to pack");

    // First, so a wrong key doesn't cost minutes.
    let config: serde_json::Value = serde_json::from_slice(&std::fs::read(option("config")?)?)?;
    let public = config["plugins"]["updater"]["pubkey"]
        .as_str()
        .unwrap_or_default();
    let public = public_key(public).context("tauri.conf.json has no public key yet. Run Set Up Keys.cmd")?;
    let secret = std::env::var("TAURI_SIGNING_PRIVATE_KEY").context("TAURI_SIGNING_PRIVATE_KEY isn't set")?;
    let password = std::env::var("TAURI_SIGNING_PRIVATE_KEY_PASSWORD").unwrap_or_default();
    let secret = secret_key(&secret, &password)?;

    let about = About {
        version: option("version")?,
        protocol: option("protocol")?.parse().context("--protocol isn't a number")?,
        date: option("date")?,
        notes: std::fs::read_to_string(option("notes")?)?.trim().into(),
        base: option("base")?,
    };
    let out = option("out")?;
    let out = Path::new(&out);
    let level = options.get("level").map_or(Ok(19), |level| level.parse())?;
    let release = pack(about, &builds, out, level)?;
    let signed = sign(&release, &secret)?;
    Release::read(&signed, &public)
        .context("The launcher wouldn't accept this. Do the two keys belong together?")?;
    std::fs::write(out.join("game.json"), signed)?;
    let size = std::fs::metadata(out.join("game.bin"))?.len();
    println!(
        "Packed {} for {} platforms: {:.1} MB",
        release.version,
        builds.len(),
        size as f64 / 1e6
    );
    Ok(())
}
