// No console window beside the launcher.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The launcher's window. src/launcher.ts calls the commands here; the work is in core.
mod login;
mod news;

use login::{Login, Pass};
use news::{News, Story};
use pixel_update::{Launcher, Progress, Release, Step, own_programs, platform, public_key};
use serde::Serialize;
use std::process::Stdio;
use std::sync::Mutex as Quick;
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::UpdaterExt;
use tokio::sync::Mutex;

/// The newest release that was published, whichever that is.
const NEWEST: &str = "https://github.com/al3xwarrior/PixelMMORPG-Releases/releases/latest/download/game.json";
/// `news.json` and the pictures it names. See Docs/Launcher.md in the game's repo.
const NEWS: &str = "https://raw.githubusercontent.com/al3xwarrior/PixelMMORPG-Releases/main/news/";
const SITE: &str = "https://pixelmmorpg.duckdns.org";

struct Desk {
    login: Login,
    news: News,
    launcher: Launcher,
    release: Quick<Option<Release>>,
    /// Held while the game's files change.
    busy: Mutex<()>,
}

type Answer<T> = Result<T, String>;

/// Every cause, for whoever has to find out what went wrong; the player gets the first line.
fn problem(err: anyhow::Error) -> String {
    eprintln!("{err:?}");
    err.to_string()
}

#[derive(Serialize)]
struct Home {
    /// Whether this computer can use DirectX.
    directx: bool,
    launcher: String,
    installed: Option<String>,
    protocol: Option<u32>,
}

#[tauri::command(async)]
fn home(app: AppHandle, desk: State<Desk>) -> Home {
    let current = desk.launcher.state().current;
    Home {
        directx: cfg!(windows),
        launcher: app.package_info().version.to_string(),
        protocol: current.as_ref().map(|game| game.protocol),
        installed: current.map(|game| game.version),
    }
}

#[derive(Serialize)]
struct Newest {
    version: String,
    date: String,
    notes: String,
    outdated: bool,
}

#[tauri::command]
async fn newest(desk: State<'_, Desk>) -> Answer<Newest> {
    let release = desk.launcher.newest().await.map_err(problem)?;
    let answer = Newest {
        version: release.version.clone(),
        date: release.date.clone(),
        notes: release.notes.clone(),
        outdated: desk.launcher.outdated(&release),
    };
    *desk.release.lock().unwrap() = Some(release);
    Ok(answer)
}

/// Passes on progress, but not more often than anyone can see.
fn calmly(tell: Channel<Progress>) -> impl Fn(Progress) + Send + Sync {
    let last: Quick<Option<(Instant, Step)>> = Quick::new(None);
    move |now| {
        let mut last = last.lock().unwrap();
        let soon =
            last.is_some_and(|(at, step)| step == now.step && at.elapsed() < Duration::from_millis(50));
        if !soon || now.done == now.total {
            *last = Some((Instant::now(), now.step));
            let _ = tell.send(now);
        }
    }
}

#[tauri::command]
async fn install(desk: State<'_, Desk>, repair: bool, tell: Channel<Progress>) -> Answer<()> {
    let _busy = desk.busy.lock().await;
    let release = desk
        .release
        .lock()
        .unwrap()
        .clone()
        .ok_or("Look for updates first")?;
    desk.launcher
        .install(&release, repair, calmly(tell))
        .await
        .map_err(problem)
}

#[tauri::command]
async fn play(app: AppHandle, desk: State<'_, Desk>, offline: bool, directx: bool) -> Answer<()> {
    let _busy = desk.busy.lock().await;
    let mut options = vec![];
    let mut login = None;
    if offline {
        // A character that only exists on this computer (the game's Network/Offline.gd).
        options.push("--offline-profile".into());
    } else {
        login = Some(desk.login.token().ok_or("Log in first")?);
        if let Some(site) = setting("PIXEL_SITE") {
            options.extend(["--site".into(), site]);
        }
    }
    // The game uses Vulkan by itself, which not every PC can.
    let engine: &[&str] = if cfg!(windows) && directx {
        &["--rendering-driver", "d3d12"]
    } else {
        &[]
    };
    desk.launcher
        .play(engine, &options, login)
        .await
        .map_err(problem)?;
    app.exit(0);
    Ok(())
}

/// The front page. saved: what the last one was, at once and without internet.
#[tauri::command]
async fn news(desk: State<'_, Desk>, saved: bool) -> Answer<Vec<Story>> {
    let stories = if saved {
        desk.news.saved()
    } else {
        desk.news.fetch(desk.launcher.client()).await
    };
    stories.map_err(problem)
}

#[tauri::command]
async fn server(desk: State<'_, Desk>) -> Answer<serde_json::Value> {
    let ask = desk
        .launcher
        .client()
        .get(format!(
            "{}/api/status",
            setting("PIXEL_SITE").unwrap_or(SITE.into())
        ))
        .timeout(Duration::from_secs(8));
    let answer = async { ask.send().await?.error_for_status()?.json().await };
    answer.await.map_err(|err| err.to_string())
}

/// Who is logged in. saved: as it was last time, at once and without internet.
#[tauri::command]
async fn pass(desk: State<'_, Desk>, saved: bool) -> Answer<Option<Pass>> {
    if saved {
        return Ok(desk.login.saved());
    }
    desk.login.check().await.map_err(problem)
}

/// Nothing, if it was cancelled.
#[tauri::command]
async fn sign_in(app: AppHandle, desk: State<'_, Desk>) -> Answer<Option<Pass>> {
    let pass = desk.login.sign_in(browse).await.map_err(problem)?;
    if pass.is_some() {
        show(&app);
    }
    Ok(pass)
}

/// The browser once more, for whoever closed the page.
#[tauri::command(async)]
fn sign_in_again(desk: State<Desk>) -> Answer<()> {
    desk.login
        .address()
        .map_or(Ok(()), |address| browse(&address))
        .map_err(problem)
}

#[tauri::command]
fn cancel_sign_in(desk: State<Desk>) {
    desk.login.cancel();
}

#[tauri::command]
async fn sign_out(desk: State<'_, Desk>) -> Answer<()> {
    desk.login.sign_out().await.map_err(problem)
}

/// Opens a page in the player's own browser.
fn browse(address: &str) -> anyhow::Result<()> {
    let opened = if cfg!(target_os = "linux") {
        // Whichever of these programs this Linux has.
        open::commands(address).into_iter().any(|mut command| {
            own_programs(&mut command);
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            command.status().is_ok_and(|ended| ended.success())
        })
    } else {
        open::that_detached(address).is_ok()
    };
    anyhow::ensure!(opened, "Couldn't open your browser");
    Ok(())
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Replaces the launcher when there's a newer one, and starts that.
#[tauri::command]
async fn renew(app: AppHandle, desk: State<'_, Desk>, tell: Channel<Progress>) -> Answer<()> {
    if cfg!(debug_assertions) {
        return Ok(());
    }
    let _busy = desk.busy.lock().await;
    let look = app
        .updater_builder()
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|err| err.to_string())?;
    let Some(mut update) = look.check().await.map_err(|err| err.to_string())? else {
        return Ok(());
    };
    // The time to look was short. The download may take longer.
    update.timeout = Some(Duration::from_secs(600));
    let tell = calmly(tell);
    let mut done = 0;
    let got = |count: usize, total: Option<u64>| {
        done += count as u64;
        tell(Progress {
            step: Step::Downloading,
            done,
            total: total.unwrap_or(0),
        });
    };
    // On Windows this ends the launcher by itself.
    update
        .download_and_install(got, || ())
        .await
        .map_err(|err| err.to_string())?;
    app.restart()
}

/// While developing, PIXEL_NEWEST, PIXEL_NEWS, PIXEL_FOLDER and PIXEL_KEY try out releases on this
/// computer, and PIXEL_SITE another website to log in to.
fn setting(name: &str) -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var(name).ok()
    } else {
        None
    }
}

fn main() {
    let context = tauri::generate_context!();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show(app);
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let key = setting("PIXEL_KEY").or_else(|| {
                Some(
                    app.config().plugins.0.get("updater")?["pubkey"]
                        .as_str()?
                        .to_string(),
                )
            });
            let key = public_key(&key.unwrap_or_default())
                .map_err(|err| format!("No public key in tauri.conf.json. Run Set Up Keys.cmd ({err})"))?;
            let folder = match setting("PIXEL_FOLDER") {
                Some(folder) => std::path::PathBuf::from(folder),
                None => app.path().app_local_data_dir()?.join("game"),
            };
            let newest = setting("PIXEL_NEWEST").unwrap_or(NEWEST.into());
            let launcher = Launcher::new(folder.clone(), newest, key, platform());
            app.manage(Desk {
                login: Login::new(
                    folder.join("login.json"),
                    setting("PIXEL_SITE").unwrap_or(SITE.into()),
                    launcher.client().clone(),
                ),
                news: News::new(folder.join("news"), setting("PIXEL_NEWS").unwrap_or(NEWS.into())),
                launcher,
                release: Quick::default(),
                busy: Mutex::default(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            home,
            news,
            newest,
            install,
            play,
            server,
            renew,
            pass,
            sign_in,
            sign_in_again,
            cancel_sign_in,
            sign_out
        ])
        .run(context)
        .expect("the launcher can't open its window");
}
