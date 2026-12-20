//! Local owner account. Credentials and revocable sessions stay outside the roast database.
use crate::{Db, allowed, model::Fields};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Form, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const TTL: i64 = 30 * 24 * 3600;
const COOKIE: &str = "hb_session";
#[derive(Clone)]
pub struct Auth {
    db: Db,
    setup: String,
    attempts: Arc<Mutex<Vec<Instant>>>,
}
fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("OS randomness unavailable");
    bytes
}
fn token() -> String {
    format!("{:x}", Sha256::digest(random::<32>()))
}
fn cookie(h: &HeaderMap) -> Option<Vec<u8>> {
    let raw = h
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|s| {
            let (k, v) = s.trim().split_once('=')?;
            (k == COOKIE && v.len() == 64).then_some(v)
        })?;
    Some(Sha256::digest(raw).to_vec())
}
fn create(path: &str) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}
impl Auth {
    pub fn open(path: &str) -> io::Result<Self> {
        let auth = format!("{path}.auth.sqlite");
        if let Err(e) = create(&auth)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e);
        }
        let db = Connection::open(auth).map_err(io::Error::other)?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS owner(id INTEGER PRIMARY KEY CHECK(id=1),name TEXT NOT NULL,hash TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS sessions(digest BLOB PRIMARY KEY,expires INTEGER NOT NULL);
        DELETE FROM sessions WHERE expires<=unixepoch();").map_err(io::Error::other)?;
        let setup = format!("{path}.setup-code");
        if !db
            .query_row("SELECT EXISTS(SELECT 1 FROM owner)", [], |r| {
                r.get::<_, bool>(0)
            })
            .map_err(io::Error::other)?
        {
            match create(&setup) {
                Ok(mut file) => writeln!(file, "{}", &token()[..32])?,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(e),
            }
            eprintln!("Owner setup pending. Read {setup} on the server.");
        }
        Ok(Self {
            db: Arc::new(Mutex::new(db)),
            setup,
            attempts: Default::default(),
        })
    }
    pub fn signed_in(&self, h: &HeaderMap) -> bool {
        allowed(h)
            && cookie(h).is_some_and(|digest| {
                self.db
                .lock()
                .unwrap()
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sessions WHERE digest=? AND expires>unixepoch())",
                    [digest],
                    |r| r.get(0),
                )
                .unwrap_or(false)
            })
    }
    fn configured(&self) -> bool {
        self.db
            .lock()
            .unwrap()
            .query_row("SELECT EXISTS(SELECT 1 FROM owner)", [], |r| r.get(0))
            .unwrap_or(true)
    }
    fn verify(&self, f: Fields, setup: bool) -> rusqlite::Result<Option<String>> {
        let name = f.get("username").map_or("", |v| v.trim());
        let pass = f.get("password").map_or("", String::as_str);
        let owner = self
            .db
            .lock()
            .unwrap()
            .query_row("SELECT name,hash FROM owner", [], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .optional()?;
        if let Some((saved, hash)) = owner {
            if setup
                || !PasswordHash::new(&hash).is_ok_and(|h| {
                    Argon2::default()
                        .verify_password(pass.as_bytes(), &h)
                        .is_ok()
                })
                || name != saved
            {
                return Ok(None);
            }
        } else {
            if !setup
                || name.is_empty()
                || name.len() > 128
                || pass.chars().count() < 15
                || f.get("confirm") != Some(&pass.to_string())
            {
                return Ok(None);
            }
            let Ok(expected) = fs::read_to_string(&self.setup) else {
                return Ok(None);
            };
            if expected.trim().len() != 32
                || !f.get("code").is_some_and(|c| c.trim() == expected.trim())
            {
                return Ok(None);
            }
            let salt = SaltString::encode_b64(&random::<16>()).unwrap();
            let Ok(hash) = Argon2::default().hash_password(pass.as_bytes(), &salt) else {
                return Ok(None);
            };
            if self.db.lock().unwrap().execute(
                "INSERT OR IGNORE INTO owner VALUES(1,?,?)",
                params![name, hash.to_string()],
            )? != 1
            {
                return Ok(None);
            }
            let _ = fs::remove_file(&self.setup);
        }
        let value = token();
        self.db.lock().unwrap().execute(
            "INSERT INTO sessions VALUES(?,unixepoch()+?)",
            params![Sha256::digest(&value).to_vec(), TTL],
        )?;
        Ok(Some(value))
    }
}
pub async fn guard(State(auth): State<Auth>, req: Request, next: Next) -> Response {
    if !allowed(req.headers()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !auth.signed_in(req.headers()) {
        if req.method() == "GET" && !req.headers().contains_key("hx-request") {
            return Redirect::to("/login").into_response();
        }
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(req).await
}
fn screen(auth: &Auth, error: &str) -> Response {
    let setup = !auth.configured();
    let (title, action, code, autocomplete, confirm) = if setup {
        (
            "Set up owner",
            "setup",
            "<p>Enter the one-time code from the .setup-code file beside your journal database. Choose a password of at least 15 characters.</p><label>Setup code<input required name='code' autocomplete='off'></label>",
            "new-password",
            "<label>Confirm password<input required type='password' name='confirm' autocomplete='new-password' minlength='15'></label>",
        )
    } else {
        ("Log in", "login", "", "current-password", "")
    };
    let html = format!(
        "<!doctype html><html lang='en'><head><meta charset='utf-8'><meta name='viewport' content='width=device-width, initial-scale=1'><title>{title} · Hot Brown</title><link rel='stylesheet' href='/site.css'></head><body><main class='login'><a href='/journal/'><img width='56' src='/mark-white.svg' alt='Hot Brown'></a><h1>{title}</h1><form method='post' action='/{action}'><p role='alert'>{error}</p>{code}<label>Username<input required name='username' autocomplete='username' maxlength='128'></label><label>Password<input required type='password' name='password' autocomplete='{autocomplete}'></label>{confirm}<button>{title}</button> <a href='/journal/'>Back to journal</a></form></main></body></html>"
    );
    Html(html).into_response()
}
async fn login(State(auth): State<Auth>, h: HeaderMap) -> Response {
    if auth.signed_in(&h) {
        return Redirect::to("/journal/").into_response();
    }
    screen(&auth, "")
}
async fn submit(State(auth): State<Auth>, uri: axum::http::Uri, Form(f): Form<Fields>) -> Response {
    {
        let mut attempts = auth.attempts.lock().unwrap();
        attempts.retain(|t| t.elapsed() < Duration::from_secs(60));
        if attempts.len() >= 6 {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                screen(&auth, "Please wait a minute before trying again."),
            )
                .into_response();
        }
        attempts.push(Instant::now());
    }
    let worker = auth.clone();
    let setup = uri.path() == "/setup";
    match tokio::task::spawn_blocking(move || worker.verify(f, setup)).await {
        Ok(Ok(Some(value))) => {
            auth.attempts.lock().unwrap().clear();
            session(&value, TTL)
        }
        Ok(Ok(None)) => (
            StatusCode::UNAUTHORIZED,
            screen(
                &auth,
                if setup {
                    "Check the setup code and matching passwords."
                } else {
                    "Incorrect username or password."
                },
            ),
        )
            .into_response(),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
fn session(value: &str, ttl: i64) -> Response {
    (
        [(
            header::SET_COOKIE,
            format!("{COOKIE}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={ttl}"),
        )],
        Redirect::to("/journal/"),
    )
        .into_response()
}
async fn logout(State(auth): State<Auth>, h: HeaderMap) -> Response {
    if let Some(digest) = cookie(&h)
        && auth
            .db
            .lock()
            .unwrap()
            .execute("DELETE FROM sessions WHERE digest=?", [digest])
            .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    session("", 0)
}
pub fn routes(auth: Auth) -> Router {
    Router::new()
        .route("/login", get(login).post(submit))
        .route("/setup", post(submit))
        .route("/logout", post(logout))
        .layer(DefaultBodyLimit::max(8192))
        .layer(middleware::from_fn(|req: Request, next: Next| async move {
            if !allowed(req.headers()) {
                return StatusCode::FORBIDDEN.into_response();
            }
            next.run(req).await
        }))
        .with_state(auth)
}
