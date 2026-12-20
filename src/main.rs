mod apparatus;
mod auth;
mod historical;
#[cfg(feature = "roest")]
mod import;
mod lab;
mod model;
mod plot;
mod records;
#[cfg(feature = "roest")]
mod roest;
mod site;
mod store;
mod ui;
use axum::{
    Router,
    extract::{DefaultBodyLimit, Form, Path, State},
    http::{HeaderMap, StatusCode, Uri, header},
    middleware,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use model::*;
use std::sync::{Arc, Mutex};
type Db = Arc<Mutex<rusqlite::Connection>>;
#[derive(Clone)]
struct App {
    db: Db,
    public: bool,
    auth: Option<auth::Auth>,
}
fn env(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.into())
}
fn error(s: String) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Html(ui::page(
            "Check the record",
            format!(
                "<h1>Check the record</h1><p>{}</p><p>Go back to revise the entry.</p>",
                ui::esc(&s)
            ),
            false,
        )),
    )
        .into_response()
}
async fn view(State(app): State<App>, uri: Uri) -> Response {
    tokio::task::spawn_blocking(move || {
        let result = (|| {
            let db = app.db.lock().unwrap();
            let b = store::read(&db)?;
            if uri.path() == "/" {
                return if app.public {
                    Ok(Html(site::page(&db, "home", None, false)?).into_response())
                } else {
                    Ok(Redirect::to("/journal/").into_response())
                };
            }
            if !app.public && matches!(uri.path(), "/export.csv" | "/export.json") {
                let csv = uri.path().ends_with("csv");
                return Ok((
                    [
                        (
                            header::CONTENT_TYPE,
                            if csv { "text/csv" } else { "application/json" },
                        ),
                        (header::CONTENT_DISPOSITION, "attachment"),
                    ],
                    store::export(&b, csv)?,
                )
                    .into_response());
            }
            ui::render(&b, uri.path(), app.public).map(|s| Html(s).into_response())
        })();
        result.unwrap_or_else(|e| {
            if app.public {
                StatusCode::NOT_FOUND.into_response()
            } else {
                error(e)
            }
        })
    })
    .await
    .unwrap()
}
async fn write(
    State(app): State<App>,
    Path(kind): Path<String>,
    Form(fields): Form<Fields>,
) -> Response {
    tokio::task::spawn_blocking(move || {
        match store::save(&mut app.db.lock().unwrap(), kind, fields) {
            Ok(loc) => operator_redirect(&loc).into_response(),
            Err(e) => error(e),
        }
    })
    .await
    .unwrap()
}
fn operator_redirect(path: &str) -> Redirect {
    if path == "/" {
        return Redirect::to("/journal/");
    }
    Redirect::to(&format!("/journal/edit{path}"))
}
fn allowed(h: &HeaderMap) -> bool {
    let val = |k: &str| h.get(k).and_then(|x| x.to_str().ok()).unwrap_or("");
    let host = val("host");
    if h.keys().any(|key| {
        matches!(key.as_str(), "forwarded" | "x-real-ip")
            || key.as_str().starts_with("x-forwarded-")
    }) {
        return false;
    }
    let allowed = env("LAB_HOSTS", "127.0.0.1,localhost");
    allowed
        .split(',')
        .any(|s| s == host.split(':').next().unwrap_or(""))
        && (!h.contains_key("origin")
            || ["http", "https"]
                .iter()
                .any(|p| val("origin") == format!("{p}://{host}")))
        && !matches!(val("sec-fetch-site"), "cross-site" | "same-site")
}
fn router(db: Db, public: bool, auth: Option<auth::Auth>) -> Router {
    let mut r = Router::new()
        .route("/", get(view))
        .route("/e/{id}", get(view))
        .route("/roasts", get(lab::view))
        .route("/roasts/{key}", get(lab::view))
        .route("/roasts/{key}/{ext}", get(lab::view))
        .route("/overlay", get(lab::view))
        .route(
            "/scope.js",
            get(|| async {
                (
                    [("content-type", "text/javascript")],
                    include_str!("../static/scope.js"),
                )
            }),
        )
        .route(
            "/style.css",
            get(|| async {
                (
                    [("content-type", "text/css")],
                    include_str!("../static/style.css"),
                )
            }),
        )
        .route(
            "/lab.js",
            get(|| async {
                (
                    [("content-type", "text/javascript")],
                    include_str!("../static/lab.js"),
                )
            }),
        )
        .route(
            "/htmx.js",
            get(|| async {
                (
                    [("content-type", "text/javascript")],
                    include_str!("../static/htmx.min.js"),
                )
            }),
        )
        .route(
            "/mark.svg",
            get(|| async {
                (
                    [("content-type", "image/svg+xml")],
                    include_str!("../static/mark.svg"),
                )
            }),
        )
        .route(
            "/mark-white.svg",
            get(|| async {
                (
                    [("content-type", "image/svg+xml")],
                    include_str!("../static/mark-white.svg"),
                )
            }),
        )
        .route(
            "/font/{face}",
            get(move |Path(face): Path<String>| async move {
                if matches!(face.as_str(), "regular" | "italic")
                    && (!public || env("PUBLIC_FONTS", "0") == "1")
                    && let Ok(bytes) =
                        tokio::fs::read(format!("{}/{face}.woff2", env("FONT_DIR", "fonts"))).await
                {
                    return ([("content-type", "font/woff2")], bytes).into_response();
                }
                StatusCode::NOT_FOUND.into_response()
            }),
        );
    if public {
        r = site::routes(r);
    } else {
        #[cfg(feature = "roest")]
        {
            r = r
                .route("/imports", get(lab::view))
                .route("/import/{action}", post(import::handle));
        }
        r = r
            .route("/lab/{action}", post(lab::write))
            .route("/weights", get(lab::view))
            .route("/studies", get(lab::view))
            .route("/save/{kind}", post(write))
            .route("/{*path}", get(view))
            .layer(DefaultBodyLimit::max(32 * 1024 * 1024))
            .layer(middleware::from_fn_with_state(
                auth.clone().expect("owner authentication"),
                auth::guard,
            ));
    }
    r.with_state(App { db, public, auth })
}
fn secured(r: Router) -> Router {
    r.layer(middleware::map_response(|mut res: Response| async move {
        for (k, v) in [
            ("cache-control", "no-store"),
            (
                "content-security-policy",
                "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
            ),
            ("x-content-type-options", "nosniff"),
        ] {
            res.headers_mut().insert(k, v.parse().unwrap());
        }
        res
    }))
}
#[derive(clap::Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Action>,
}
#[derive(clap::Subcommand)]
enum Action {
    Static,
    Historical(historical::Args),
    #[cfg(feature = "roest")]
    Preview(roest::Scope),
    #[cfg(feature = "roest")]
    Import {
        #[command(flatten)]
        scope: roest::Scope,
        #[arg(long)]
        confirm_unit_g: bool,
    },
}
#[tokio::main]
async fn main() -> std::io::Result<()> {
    use clap::Parser;
    if let Some(command) = Cli::parse().command {
        return match command {
            Action::Static => site::export(),
            Action::Historical(args) => historical::run(args),
            #[cfg(feature = "roest")]
            Action::Preview(scope) => import::run_cli(scope, false, false).await,
            #[cfg(feature = "roest")]
            Action::Import {
                scope,
                confirm_unit_g,
            } => import::run_cli(scope, true, confirm_unit_g).await,
        }
        .map_err(std::io::Error::other);
    }
    let db = Arc::new(Mutex::new(
        store::open(&env("DB_PATH", "hotbrown.sqlite")).expect("open journal"),
    ));
    let lab = tokio::net::TcpListener::bind(env("LAB_ADDR", "127.0.0.1:8787")).await?;
    let addr = lab.local_addr()?;
    let operator = addr.ip().is_loopback() && env("PUBLIC_ONLY", "0") != "1";
    let auth = if operator {
        Some(auth::Auth::open(&env("DB_PATH", "hotbrown.sqlite"))?)
    } else {
        None
    };
    let mut app = router(db.clone(), true, auth.clone());
    if let Some(owner) = auth {
        app = app
            .merge(auth::routes(owner.clone()))
            .nest("/journal/edit", router(db, false, Some(owner)))
            .route(
                "/journal/edit/",
                get(|| async { Redirect::to("/journal/") }),
            );
    }
    eprintln!("Hot Brown http://{addr}/ (local journal enabled: {operator})");
    axum::serve(lab, secured(app)).await
}
