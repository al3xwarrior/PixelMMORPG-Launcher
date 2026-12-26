//! Logging in with Discord, through the browser. The game gets the login from here when it starts
//! (its Network/Account.gd). The backend's side is its src/auth.rs.
use anyhow::{Context, Result, anyhow, bail};
use reqwest::{Client, Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};

/// For the whole of it, with Discord's own questions.
const PATIENCE: Duration = Duration::from_secs(600);
const LONGEST_REQUEST: usize = 4096;

/// Who is logged in, for the window. It never gets the token.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pass {
    /// On Discord.
    username: String,
    /// Nothing before they picked a name in the game.
    character: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Saved {
    /// Which website this is a login for. No other one ever sees the token.
    site: String,
    token: String,
    pass: Pass,
}

struct Waiting {
    address: String,
    /// Dropping this ends the wait.
    _stop: oneshot::Sender<()>,
}

pub struct Login {
    file: PathBuf,
    site: String,
    client: Client,
    saved: Mutex<Option<Saved>>,
    waiting: Mutex<Option<Waiting>>,
}

impl Login {
    pub fn new(file: PathBuf, site: String, client: Client) -> Login {
        let saved = std::fs::read(&file)
            .ok()
            .and_then(|data| serde_json::from_slice::<Saved>(&data).ok())
            .filter(|saved| saved.site == site);
        Login {
            file,
            site,
            client,
            saved: Mutex::new(saved),
            waiting: Mutex::default(),
        }
    }

    /// As it was last time, at once and without internet.
    pub fn saved(&self) -> Option<Pass> {
        Some(self.saved.lock().unwrap().as_ref()?.pass.clone())
    }

    pub fn token(&self) -> Option<String> {
        Some(self.saved.lock().unwrap().as_ref()?.token.clone())
    }

    fn keep(&self, token: String, pass: Pass) -> Result<()> {
        let saved = Saved {
            site: self.site.clone(),
            token,
            pass,
        };
        write_private(&self.file, &serde_json::to_vec_pretty(&saved)?).context("Can't save the login")?;
        *self.saved.lock().unwrap() = Some(saved);
        Ok(())
    }

    fn forget(&self) -> Result<()> {
        *self.saved.lock().unwrap() = None;
        match std::fs::remove_file(&self.file) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
                Err(err).context("Can't remove the login")
            }
            _ => Ok(()),
        }
    }

    /// The answer, or its status and what to tell the player.
    async fn ask(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Value,
    ) -> Result<Value, Refusal> {
        let away = |_| Refusal {
            status: None,
            text: "Can't reach the account server".into(),
        };
        let mut ask = self
            .client
            .request(method.clone(), format!("{}/api{path}", self.site))
            .timeout(Duration::from_secs(10));
        if let Some(token) = token {
            ask = ask.bearer_auth(token);
        }
        if method != Method::GET {
            ask = ask.json(&body);
        }
        let answer = ask.send().await.map_err(away)?;
        let status = answer.status();
        let data: Value = answer.json().await.unwrap_or_default();
        if status.is_success() {
            return Ok(data);
        }
        let text = data["error"]
            .as_str()
            .unwrap_or("The account server has a problem");
        Err(Refusal {
            status: Some(status),
            text: text.into(),
        })
    }

    async fn who(&self, token: &str) -> Result<Pass, Refusal> {
        let who = self.ask(Method::GET, "/me", Some(token), Value::Null).await?;
        Ok(Pass {
            username: who["username"].as_str().unwrap_or_default().into(),
            character: who["character"]["name"].as_str().map(Into::into),
        })
    }

    /// Whether the login still works, and what they're called now.
    pub async fn check(&self) -> Result<Option<Pass>> {
        let Some(token) = self.token() else {
            return Ok(None);
        };
        let who = self.who(&token).await;
        // Logged out, or in as somebody else, while this was on its way.
        if self.token().as_ref() != Some(&token) {
            return Ok(self.saved());
        }
        match who {
            Ok(pass) => {
                self.keep(token, pass.clone())?;
                Ok(Some(pass))
            }
            Err(no) if no.status == Some(StatusCode::UNAUTHORIZED) => {
                self.forget()?;
                bail!("Your login ran out. Log in again")
            }
            // The server says no, which is worth knowing. That it's away shows elsewhere.
            Err(no) if no.status == Some(StatusCode::FORBIDDEN) => bail!(no.text),
            Err(_) => Ok(self.saved()),
        }
    }

    pub async fn sign_out(&self) -> Result<()> {
        let token = self.token();
        self.forget()?;
        if let Some(token) = token {
            let gone = self
                .ask(Method::POST, "/auth/logout", Some(&token), json!({}))
                .await;
            if let Err(no) = gone {
                eprintln!("The website still knows this login: {}", no.text);
            }
        }
        Ok(())
    }

    /// Opens the browser, and waits for it to come back to a port on this computer with a code that
    /// only this launcher can trade for a login. Nothing, if it was cancelled.
    pub async fn sign_in(&self, open: impl Fn(&str) -> Result<()>) -> Result<Option<Pass>> {
        let door = TcpListener::bind(("127.0.0.1", 0))
            .await
            .context("Couldn't wait for your browser. Is a firewall in the way?")?;
        let secret = secret()?;
        let address = format!(
            "{}/api/auth/discord?port={}&challenge={}",
            self.site,
            door.local_addr()?.port(),
            hex::encode(Sha256::digest(&secret)),
        );
        let (stop, stopped) = oneshot::channel::<()>();
        // This ends one that was still waiting.
        *self.waiting.lock().unwrap() = Some(Waiting {
            address: address.clone(),
            _stop: stop,
        });
        let result: Result<_> = tokio::select! {
            _ = stopped => return Ok(None),
            result = async {
                open(&address)?;
                let code = tokio::time::timeout(PATIENCE, code(&door))
                    .await
                    .map_err(|_| anyhow!("That took too long. Try again"))??;
                let trade = json!({ "code": code, "verifier": secret });
                let answer = self.ask(Method::POST, "/auth/token", None, trade).await?;
                let token = answer["token"].as_str().context("The account server has a problem")?;
                Ok((token.to_string(), self.who(token).await?))
            } => result,
        };
        *self.waiting.lock().unwrap() = None;
        let (token, pass) = result?;
        self.keep(token, pass.clone())?;
        Ok(Some(pass))
    }

    pub fn cancel(&self) {
        *self.waiting.lock().unwrap() = None;
    }

    /// The page that is being waited for, to open it once more.
    pub fn address(&self) -> Option<String> {
        Some(self.waiting.lock().unwrap().as_ref()?.address.clone())
    }
}

#[derive(Debug)]
struct Refusal {
    /// Nothing without any answer.
    status: Option<StatusCode>,
    text: String,
}

impl From<Refusal> for anyhow::Error {
    fn from(no: Refusal) -> Self {
        anyhow!(no.text)
    }
}

fn secret() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|err| anyhow!("No random numbers: {err}"))?;
    Ok(hex::encode(bytes))
}

/// Written whole, and on Linux and Mac only for this user. On Windows the folder already is.
fn write_private(file: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(file.parent().context("The login has no folder")?)?;
    let new = file.with_extension("new");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(&new)?;
    out.write_all(data)?;
    out.sync_all()?;
    drop(out);
    Ok(std::fs::rename(new, file)?)
}

/// Waits for the browser to bring the code. Browsers also open spare connections that say nothing,
/// and ask for an icon, so each gets its own time.
async fn code(door: &TcpListener) -> Result<String> {
    let (tell, mut told) = mpsc::channel(1);
    loop {
        tokio::select! {
            guest = door.accept() => {
                let Ok((guest, _)) = guest else { continue };
                let tell = tell.clone();
                tokio::spawn(async move {
                    if let Ok(Some(code)) = greet(guest).await {
                        let _ = tell.send(code).await;
                    }
                });
            }
            Some(code) = told.recv() => return Ok(code),
        }
    }
}

/// The launcher's font, for the page your browser ends on.
const FONT: &[u8] = include_bytes!("../../src/fonts/GeoFont-Regular.otf");

async fn greet(mut guest: TcpStream) -> Result<Option<String>> {
    let mut heard = vec![];
    let listen = async {
        while !heard.contains(&b'\n') && heard.len() < LONGEST_REQUEST {
            if guest.read_buf(&mut heard).await? == 0 {
                break;
            }
        }
        anyhow::Ok(())
    };
    tokio::time::timeout(Duration::from_secs(5), listen).await??;
    let found = code_in(&String::from_utf8_lossy(&heard));
    let (status, text) = match found {
        Some(_) => ("200 OK", "You're logged in. Go back to the launcher!"),
        None => ("404 Not Found", "Nothing here."),
    };
    let font = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, FONT);
    let page = format!(
        "<!doctype html><meta charset=utf-8><title>Veywind</title>\
         <style>@font-face{{font-family:GeoFont;src:url(data:font/otf;base64,{font})}}</style>\
         <body style='font:20px GeoFont,sans-serif;text-align:center;padding-top:20vh;color:#1b2136;background:#efe0bf'>{text}"
    );
    let answer = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    // The code counts, even if the browser has stopped listening.
    let _ = guest.write_all(answer.as_bytes()).await;
    let _ = guest.shutdown().await;
    Ok(found)
}

fn code_in(request: &str) -> Option<String> {
    let code = request.strip_prefix("GET /?code=")?.split_once(' ')?.0;
    let fits = code.len() == 64 && code.bytes().all(|letter| letter.is_ascii_hexdigit());
    fits.then(|| code.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const CODE: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn only_a_code_is_a_code() {
        assert_eq!(
            code_in(&format!("GET /?code={CODE} HTTP/1.1\r\n")).as_deref(),
            Some(CODE)
        );
        for request in [
            "",
            "GET /favicon.ico HTTP/1.1\r\n",
            "GET /?code=abc HTTP/1.1\r\n",
            &format!("POST /?code={CODE} HTTP/1.1"),
            &format!("GET /?code={CODE}&x=1 HTTP/1.1"),
        ] {
            assert_eq!(code_in(request), None, "{request}");
        }
    }

    /// An account server that knows one login.
    async fn site(status: &'static str, me: &'static str) -> String {
        let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", door.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut guest, _)) = door.accept().await {
                let mut heard = vec![0; 8192];
                let size = guest.read(&mut heard).await.unwrap();
                let heard = String::from_utf8_lossy(&heard[..size]).to_lowercase();
                let (status, body) = if heard.starts_with("post /api/auth/token") {
                    ("200 OK", r#"{"token":"secret"}"#)
                } else if heard.starts_with("get /api/me") && heard.contains("authorization: bearer secret") {
                    (status, me)
                } else {
                    ("200 OK", "{}")
                };
                let answer = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                guest.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        address
    }

    const FERN: &str = r#"{"username":"fern","character":{"name":"Fern"}}"#;

    fn login(folder: &Path, site: &str) -> Login {
        Login::new(folder.join("login.json"), site.into(), Client::new())
    }

    /// A browser that comes straight back, after a spare connection and an icon.
    fn browser(address: &str) -> Result<()> {
        let port = address.split_once("port=").unwrap().1.split_once('&').unwrap().0;
        let port: u16 = port.parse()?;
        tokio::spawn(async move {
            let _spare = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            for path in ["/favicon.ico", &format!("/?code={CODE}")] {
                let mut line = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                line.write_all(format!("GET {path} HTTP/1.1\r\n\r\n").as_bytes())
                    .await
                    .unwrap();
                let mut page = String::new();
                line.read_to_string(&mut page).await.unwrap();
            }
        });
        Ok(())
    }

    #[tokio::test]
    async fn logs_in_and_out() {
        let folder = tempfile::tempdir().unwrap();
        let site = site("200 OK", FERN).await;
        let desk = login(folder.path(), &site);
        assert!(desk.saved().is_none());
        let pass = desk.sign_in(browser).await.unwrap().unwrap();
        assert_eq!(pass.character.as_deref(), Some("Fern"));
        assert!(desk.address().is_none());
        // Still there next time, but not for another website.
        let again = login(folder.path(), &site);
        assert_eq!(again.saved(), Some(pass));
        assert_eq!(again.token().as_deref(), Some("secret"));
        assert!(login(folder.path(), "http://127.0.0.1:1").token().is_none());
        again.sign_out().await.unwrap();
        assert!(login(folder.path(), &site).token().is_none());
    }

    #[tokio::test]
    async fn waiting_can_stop() {
        let folder = tempfile::tempdir().unwrap();
        let desk = Arc::new(login(folder.path(), "http://127.0.0.1:1"));
        let start = |desk: Arc<Login>| tokio::spawn(async move { desk.sign_in(|_| Ok(())).await });
        let first = start(desk.clone());
        while desk.address().is_none() {
            tokio::task::yield_now().await;
        }
        let before = desk.address();
        let second = start(desk.clone());
        // Starting again ends the first, and leaves the second waiting.
        assert!(first.await.unwrap().unwrap().is_none());
        assert!(desk.address().is_some() && desk.address() != before);
        desk.cancel();
        assert!(second.await.unwrap().unwrap().is_none());
    }

    #[tokio::test]
    async fn a_login_ends_only_when_the_server_says_so() {
        let folder = tempfile::tempdir().unwrap();
        let start = |site: &str| {
            let saved =
                json!({ "site": site, "token": "secret", "pass": { "username": "fern", "character": null } });
            std::fs::write(folder.path().join("login.json"), saved.to_string()).unwrap();
            login(folder.path(), site)
        };
        // No internet, and a server with a problem.
        assert!(start("http://127.0.0.1:1").check().await.unwrap().is_some());
        assert!(
            start(&site("502 Bad Gateway", "").await)
                .check()
                .await
                .unwrap()
                .is_some()
        );
        let barred = start(&site("403 Forbidden", r#"{"error":"You're not on the whitelist."}"#).await);
        assert_eq!(
            barred.check().await.unwrap_err().to_string(),
            "You're not on the whitelist."
        );
        assert!(barred.token().is_some());
        let out = start(&site("401 Unauthorized", "{}").await);
        assert!(out.check().await.is_err());
        assert!(out.token().is_none() && !folder.path().join("login.json").exists());
    }
}
