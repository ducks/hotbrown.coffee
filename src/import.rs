use crate::{model::*, records, roest::*, store};
use clap::{Parser, Subcommand};
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Action>,
}
#[derive(Subcommand)]
enum Action {
    Preview(Scope),
    Import {
        #[command(flatten)]
        scope: Scope,
        #[arg(long)]
        confirm_unit_g: bool,
    },
}
pub async fn cli() -> Result<bool> {
    let Some(action) = Cli::parse().command else {
        return Ok(false);
    };
    let (scope, write, grams) = match action {
        Action::Preview(s) => (s, false, false),
        Action::Import {
            scope,
            confirm_unit_g,
        } => (scope, true, confirm_unit_g),
    };
    if write {
        check(
            scope.id.is_some() || scope.batches.is_some(),
            "Preview dates first, then explicitly select --id or --batches.",
        )?;
    }
    let source = Source::open(&scope)?;
    let rows = source.list(&scope).await?;
    let mut db = store::open(&crate::env("DB_PATH", "hotbrown.sqlite"))?;
    for r in &rows {
        println!(
            "{} · {} · {:?} · {} · {}",
            r.id,
            r.machine_id,
            r.batch,
            r.start.map_or("undated".into(), |t| t.to_rfc3339()),
            if exists(&db, &r.id)? {
                "imported"
            } else {
                "available"
            }
        );
    }
    if write {
        if let Some(s) = &scope.batches {
            let set = parse_batches(s)?;
            check(
                rows.len() == set.len()
                    && rows
                        .iter()
                        .filter_map(|r| r.batch)
                        .collect::<std::collections::BTreeSet<_>>()
                        == set,
                "Requested batches missing or ambiguous. Select exact IDs.",
            )?;
        }
        let data = source.fetch(&rows.iter().collect::<Vec<_>>()).await?;
        for (id, new) in records::insert(&mut db, data)? {
            if grams && new {
                records::annotate(
                    &db,
                    &format!("r{id}"),
                    Fields::from([("unit".into(), "g".into())]),
                )?;
            }
            println!(
                "r{id} · {}",
                if new {
                    "imported privately"
                } else {
                    "already present"
                }
            );
        }
    }
    Ok(true)
}
pub fn exists(db: &rusqlite::Connection, id: &str) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM captures WHERE source='ROEST' AND external_id=?)",
        [id],
        |r| r.get(0),
    )
    .map_err(store::err)
}

use crate::{
    App,
    ui::{esc, page},
};
use axum::{
    extract::{Form, Path, State},
    response::{Html, IntoResponse, Response},
};
pub fn form() -> String {
    let machine = esc(&crate::env("ROEST_MACHINE", ""));
    format!(
        "<h1>Import roasts</h1><p>Preview a shared machine. Only checked records will be copied. Dates are inclusive UTC.</p><form action='/import/preview' method='post'><div class='grid'><label>Source<select name='source'><option value='archive'>ROEST · local archive</option><option value='live'>ROEST · Connect</option></select></label><label>Machine<input required type='number' name='machine' min='1' value='{machine}'></label><label class='wide'>Batches · number, range or list<input name='batches'></label><label>From<input type='date' name='since'></label><label>Through<input type='date' name='until'></label></div><button>Preview</button></form>"
    )
}
pub async fn handle(
    State(a): State<App>,
    Path(action): Path<String>,
    Form(f): Form<Fields>,
) -> Response {
    match run(a, &action, f).await {
        Ok(s) => Html(page("Import", s, false)).into_response(),
        Err(e) => crate::error(e),
    }
}
async fn run(a: App, action: &str, f: Fields) -> Result<String> {
    let filter = scope(&f)?;
    let (source, filter) =
        tokio::task::spawn_blocking(move || Source::open(&filter).map(|s| (s, filter)))
            .await
            .map_err(store::err)??;
    let rows = source.list(&filter).await?;
    let mut s = form();
    if action == "preview" {
        s += "<h2>Available records</h2><form action='/import/selected' method='post'>";
        for k in ["machine", "source", "batches", "since", "until"] {
            if let Some(v) = f.get(k) {
                s += &format!("<input type='hidden' name='{k}' value='{}'>", esc(v));
            }
        }
        let db = a.db.lock().unwrap();
        for r in &rows {
            let known = exists(&db, &r.id)?;
            let batch = r.batch.map_or("—".into(), |b| b.to_string());
            s += &format!(
                "<label class='choice'><input type='checkbox' name='pick_{}' {}>Batch {} · {} · {} · {}</label>",
                esc(&r.id),
                if known { "disabled" } else { "" },
                batch,
                r.start.map_or("—".into(), |t| t.to_rfc3339()),
                esc(r.profile_name.as_deref().unwrap_or("—")),
                if known {
                    "Already imported"
                } else {
                    "Available"
                }
            );
        }
        if rows.is_empty() {
            s += "<p>No matching roasts.</p>"
        } else {
            s += "<button>Import selected privately</button>";
        }
        s += "</form>";
    } else {
        check(action == "selected", "Unknown operation.")?;
        let picks: Vec<_> = rows
            .iter()
            .filter(|r| f.contains_key(&format!("pick_{}", r.id)))
            .collect();
        check(
            picks.len() == f.keys().filter(|k| k.starts_with("pick_")).count(),
            "Selected records unavailable. Preview again.",
        )?;
        let data = source.fetch(&picks).await?;
        let ids =
            tokio::task::spawn_blocking(move || records::insert(&mut a.db.lock().unwrap(), data))
                .await
                .map_err(store::err)??;
        s = "<h1>Import log</h1>".into();
        for (id, new) in ids {
            s += &format!(
                "<p><a href='/roasts/r{id}'>R{id}</a> · {}</p>",
                if new {
                    "Imported privately"
                } else {
                    "Already imported"
                }
            );
        }
        s += "<a href='/'>Open Journal</a>";
    }
    Ok(s)
}
