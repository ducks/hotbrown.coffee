//! The live site and static export share one publication-only renderer.
use crate::{App, env, lab, model::Result, records, store, ui};
use axum::{
    Router,
    extract::State,
    http::StatusCode,
    response::{Html, IntoResponse, Redirect, Response},
    routing::get,
};
use rusqlite::Connection;
use std::{fmt::Write, fs, path::Path};

const CSS: &str = include_str!("../static/site/site.css");
const THEME: &str = include_str!("../static/site/theme.js");

pub fn routes(mut r: Router<App>) -> Router<App> {
    for slug in ["about", "equipment", "journal", "experiments", "profiles"]
        .into_iter()
        .chain(crate::apparatus::paths())
    {
        r = r
            .route(
                &format!("/{slug}/"),
                get(
                    move |State(app): State<App>, headers: axum::http::HeaderMap| async move {
                        let access = app.auth.as_ref().map(|auth| auth.signed_in(&headers));
                        tokio::task::spawn_blocking(move || {
                            let db = app.db.lock().unwrap();
                            match page(&db, slug, access, false) {
                                Ok(html) => Html(html).into_response(),
                                Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                            }
                        })
                        .await
                        .unwrap()
                    },
                ),
            )
            .route(
                &format!("/{slug}"),
                get(move || async move { Redirect::permanent(&format!("/{slug}/")) }),
            );
    }
    r.route("/lab", get(|| async { Redirect::permanent("/journal/") }))
        .route("/lab/", get(|| async { Redirect::permanent("/journal/") }))
        .route("/hb", get(home))
        .route("/hb/", get(home))
        .route(
            "/site.css",
            get(|| async { ([("content-type", "text/css")], CSS) }),
        )
        .route(
            "/theme.js",
            get(|| async { ([("content-type", "text/javascript")], THEME) }),
        )
        .route("/fonts/{file}", get(font))
}
async fn home() -> Redirect {
    Redirect::permanent("/")
}
async fn font(axum::extract::Path(file): axum::extract::Path<String>) -> Response {
    if env("PUBLIC_FONTS", "1") == "1"
        && matches!(file.as_str(), "regular.woff2" | "italic.woff2")
        && let Ok(bytes) = tokio::fs::read(Path::new(&env("FONT_DIR", "fonts")).join(file)).await
    {
        return ([("content-type", "font/woff2")], bytes).into_response();
    }
    StatusCode::NOT_FOUND.into_response()
}

const LAB: &str = include_str!("../static/site/lab.html");
fn lab_tabs(slug: &str, access: Option<bool>) -> String {
    let mut tabs = String::new();

    for (path, name) in [
        ("journal", "Journal"),
        ("experiments", "Experiments"),
        ("profiles", "Profiles"),
    ] {
        let current = if path == slug {
            " aria-current='page'"
        } else {
            ""
        };
        write!(tabs, "<a href='/{path}/'{current}>{name}</a>").unwrap();
    }
    let owner = access == Some(true);
    if owner {
        if slug == "experiments" {
            tabs += "<a href='/journal/edit/studies'>Edit</a>";
        }
        if slug == "profiles" {
            tabs += "<a href='/journal/edit/profiles'>Edit</a>";
        }
        tabs += "<form class='edit' method='post' action='/logout'><button>Log out</button></form>";
    } else if access.is_some() {
        tabs += "<a class='edit' href='/login'>Log in</a>";
    }
    tabs
}
pub fn workspace(title: &str, body: &str, public: bool) -> String {
    let slug = match title {
        "Experiments" => "experiments",
        "Profiles" => "profiles",
        _ => "journal",
    };
    let tabs = lab_tabs(slug, if public { None } else { Some(true) });
    LAB.replace("<!--canonical-->","")
        .replace("<!--title-->",title)
        .replace("<!--tabs-->",&tabs)
        .replace("<!--heading-->","")
        .replace("data-layout=\"journal\"","data-layout=\"records\" hx-history=\"false\"")
        .replace("<main>","<main class='workspace'>")
        .replace("</head>",r#"<meta name="htmx-config" content='{"historyCacheSize":0,"includeIndicatorStyles":false,"allowEval":false}'><link rel="stylesheet" href="/style.css"><script defer src="/htmx.js"></script><script defer src="/lab.js"></script><script defer src="/scope.js"></script></head>"#)
        .replace("<!--reports-->",body)
}

pub fn page(db: &Connection, slug: &str, access: Option<bool>, offline: bool) -> Result<String> {
    let template = match slug {
        "home" => include_str!("../static/site/home.html"),
        "about" => include_str!("../static/site/about.html"),
        "equipment" => return crate::apparatus::page(db, slug, offline),
        path if path.starts_with("equipment/") => return crate::apparatus::page(db, path, offline),
        "journal" | "experiments" | "profiles" => LAB,
        _ => return Err("Unknown page".into()),
    };
    let mut reports = String::new();
    let owner = access == Some(true);
    let title = match slug {
        "journal" => "Journal",
        "experiments" => "Experiments",
        "profiles" => "Profiles",
        _ => "",
    };
    let tabs = lab_tabs(slug, access);
    if slug == "journal" {
        reports = lab::journal(db, owner, offline)?;
    } else if slug == "experiments" {
        for (id, fields) in lab::studies_list(db)? {
            if let (Some(question), Some(summary)) = (
                fields.get("released_question"),
                fields.get("released_summary"),
            ) {
                write!(reports,"<section class='reports'><small>EX-{id:04}</small><h2>{}</h2><p>{}</p></section>",ui::esc(question),ui::esc(summary)).unwrap();
            }
        }
    } else if slug == "profiles" {
        let keys = lab::choices(db, true)?;
        let book = store::read(db)?;
        for k in &keys {
            let report = records::load(db, k, true)?;
            let r = &report.record;
            let date = ui::esc(
                r.started
                    .as_deref()
                    .unwrap_or("")
                    .split('T')
                    .next()
                    .unwrap_or(""),
            );
            let title = ui::esc(
                r.coffee
                    .get("origin")
                    .map(String::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Roast report"),
            );

            let url = if let Some(id) = k.strip_prefix('m') {
                format!("/e/{id}")
            } else {
                format!("/roasts/{k}")
            };
            let slash = if offline { "/" } else { "" };
            let profile = if let Some(id) = k.strip_prefix('m') {
                id.parse()
                    .ok()
                    .and_then(|id| crate::model::release(&book, id))
                    .map(|e| e.get("recipe"))
            } else {
                r.profile.as_deref()
            };
            if let Some(profile) = profile.filter(|text| !text.trim().is_empty()) {
                write!(reports,"<section class='reports'><small>{date} · {k}</small><h2><a href='{url}{slash}'>{title}</a></h2><p>{}</p></section>",ui::esc(profile)).unwrap();
            }
        }
    }
    if reports.is_empty() && !title.is_empty() {
        let (label, heading, copy) = match slug {
            "experiments" => (
                "Research questions",
                "Further research required.",
                "Experiments bring related roasts together to test one change at a time. No findings published yet.",
            ),
            "profiles" => (
                "Reference settings",
                "No profiles published yet.",
                "Each profile links back to the roast that produced it.",
            ),
            _ => (
                "Roast records",
                "No roasts published yet.",
                "The journal pairs roast curves with observations from the cup.",
            ),
        };
        write!(
            reports,
            "<section><small>{label}</small><h2>{heading}</h2><p>{copy}</p></section>"
        )
        .unwrap();
    }
    let template = if slug == "journal" {
        template
            .replace("data-layout=\"journal\"", "data-layout=\"records\"")
            .replace("</head>", "<script defer src='/lab.js'></script></head>")
    } else {
        template.to_owned()
    };
    Ok(template
        .replace(
            "<!--canonical-->",
            &format!("<link rel='canonical' href='https://hotbrown.coffee/{slug}/'>"),
        )
        .replace(
            "<!--heading-->",
            r#"<div class="chapter"><small>Lab</small><h1><!--title--></h1></div>"#,
        )
        .replace("<!--title-->", title)
        .replace("<!--tabs-->", &tabs)
        .replace("<!--reports-->", &reports))
}

fn save(root: &Path, path: &str, data: impl AsRef<[u8]>) -> Result<()> {
    let dest = root.join(path);
    fs::create_dir_all(dest.parent().unwrap()).map_err(store::err)?;
    fs::write(dest, data).map_err(store::err)
}

pub fn export() -> Result<()> {
    let mut db = Connection::open_with_flags(
        env("DB_PATH", "hotbrown.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(store::err)?;
    let db = db.transaction().map_err(store::err)?;
    let out = Path::new("target/site");
    let stage = Path::new("target/site.build");
    fs::create_dir_all("target").map_err(store::err)?;
    fs::create_dir(stage).map_err(store::err)?;
    let result = build(&db, stage);
    if let Err(e) = result {
        let _ = fs::remove_dir_all(stage);
        return Err(e);
    }
    if out.exists() {
        if !out.join(".hotbrown-export").is_file() {
            return Err("Move the existing target/site directory before exporting.".into());
        }
        fs::remove_dir_all(out).map_err(store::err)?;
    }
    fs::rename(stage, out).map_err(store::err)?;
    println!("Public site written to target/site");
    Ok(())
}
fn build(db: &Connection, root: &Path) -> Result<()> {
    save(root, ".hotbrown-export", "")?;
    for (path, body) in [
        ("site.css", CSS),
        ("theme.js", THEME),
        ("mark.svg", include_str!("../static/mark.svg")),
        ("mark-white.svg", include_str!("../static/mark-white.svg")),
        ("style.css", include_str!("../static/style.css")),
        ("scope.js", include_str!("../static/scope.js")),
        ("htmx.js", include_str!("../static/htmx.min.js")),
        ("lab.js", include_str!("../static/lab.js")),
    ] {
        save(root, path, body)?;
    }
    if env("PUBLIC_FONTS", "1") == "1" {
        for face in ["regular", "italic"] {
            let file = format!("{face}.woff2");
            let src = Path::new(&env("FONT_DIR", "fonts")).join(&file);
            if src.exists() {
                save(
                    root,
                    &format!("fonts/{file}"),
                    fs::read(src).map_err(store::err)?,
                )?;
            }
        }
    }
    for slug in [
        "home",
        "about",
        "equipment",
        "journal",
        "experiments",
        "profiles",
    ]
    .into_iter()
    .chain(crate::apparatus::paths())
    {
        let path = if slug == "home" {
            "index.html".into()
        } else {
            format!("{slug}/index.html")
        };
        save(root, &path, page(db, slug, None, true)?)?;
    }
    let book = store::read(db)?;
    for key in lab::choices(db, true)? {
        let report = records::load(db, &key, true)?;
        let dir = format!("roasts/{key}");
        let html = ui::page("Roast record", lab::detail(&key, &report, true)?, true);
        save(root, &format!("{dir}/index.html"), html)?;
        save(
            root,
            &format!("{dir}/data.json"),
            serde_json::to_vec(&report).map_err(store::err)?,
        )?;
        save(root, &format!("{dir}/data.csv"), report.record.csv()?)?;
        if let Some(id) = key.strip_prefix('m') {
            let mut html = ui::render(&book, &format!("/e/{id}"), true)?;
            html = html.replace(
                "</main>",
                &format!("<p><a href='/{dir}/'>Telemetry and downloads</a></p></main>"),
            );
            save(root, &format!("e/{id}/index.html"), html)?;
        }
    }
    Ok(())
}
