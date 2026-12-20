//! Read-only routes always choose a publication snapshot on the visitor listener.
use crate::{
    App, error,
    model::*,
    records::*,
    store::{err, read},
    ui::{esc, page},
};
use axum::{
    extract::{Form, Path, Query, State},
    http::{StatusCode, Uri, header},
    response::{Html, IntoResponse, Response},
};
use rusqlite::{Connection, params};
use std::fmt::Write;

pub async fn view(State(a): State<App>, uri: Uri, Query(q): Query<Fields>) -> Response {
    tokio::task::spawn_blocking(move || {
        let db = a.db.lock().unwrap();
        render(&db, a.public, uri.path(), &q).unwrap_or_else(|e| {
            if a.public {
                StatusCode::NOT_FOUND.into_response()
            } else {
                error(e)
            }
        })
    })
    .await
    .unwrap()
}
pub fn compact_switch() -> &'static str {
    "<label class='expand'><input type='checkbox'>Full view</label>"
}
fn html(title: &str, s: String, p: bool) -> Response {
    let body = if matches!(title, "Roasts" | "Compare") {
        format!("{}{}", compact_switch(), s)
    } else {
        s
    };
    Html(page(title, body, p)).into_response()
}
fn download(bytes: Vec<u8>, csv: bool) -> Response {
    (
        [
            (
                header::CONTENT_TYPE,
                if csv { "text/csv" } else { "application/json" },
            ),
            (
                header::CONTENT_DISPOSITION,
                if csv {
                    "attachment; filename=measurements.csv"
                } else {
                    "attachment; filename=roast.json"
                },
            ),
        ],
        bytes,
    )
        .into_response()
}
fn render(db: &Connection, p: bool, path: &str, q: &Fields) -> Result<Response> {
    let parts: Vec<_> = path.trim_matches('/').split('/').collect();
    match parts.as_slice() {
        ["roasts"] => Ok(axum::response::Redirect::to("/journal/").into_response()),
        ["roasts", key] => {
            let report = load(db, key, p)?;
            let mut body = detail(key, &report, p)?;
            if !p && key.starts_with('r') {
                body += "<div class='editor'>";
                body += &edit(db, key, &report.record)?;
                body += "</div>";
            }
            if key.starts_with('m') {
                write!(
                    body,
                    "<p><a href='/e/{}'>Original journal entry</a></p>",
                    key_id(key, 'm')?
                )
                .unwrap();
            }
            Ok(html("Roast record", body, p))
        }
        ["roasts", key, ext] => {
            let report = load(db, key, p)?;
            match *ext {
                "data.json" => Ok(download(serde_json::to_vec(&report).map_err(err)?, false)),
                "data.csv" => Ok(download(report.record.csv()?, true)),
                "metadata" | "points" if !p => {
                    let id = key_id(key, 'r')?;
                    Ok(download(
                        db.query_row(
                            if *ext == "points" {
                                "SELECT raw_samples FROM captures WHERE id=?"
                            } else {
                                "SELECT raw_metadata FROM captures WHERE id=?"
                            },
                            [id],
                            |r| r.get(0),
                        )
                        .map_err(err)?,
                        false,
                    ))
                }
                _ => Err("Unavailable".into()),
            }
        }
        ["overlay"] => Ok(html("Compare", compare(db, q, p)?, p)),
        ["weights"] if !p => Ok(html("Weights", weights(db)?, false)),
        ["studies"] if !p => Ok(html("Experiments", studies(db, q)?, false)),
        #[cfg(feature = "roest")]
        ["imports"] if !p => Ok(html("Import", crate::import::form(), false)),
        _ => Err("Unavailable".into()),
    }
}
fn val(f: &Fields, k: &str) -> String {
    esc(f.get(k).map_or("", String::as_str))
}
fn show(v: Option<f64>) -> String {
    v.map_or("—".into(), |v| v.to_string())
}
fn pct(v: Option<f64>) -> String {
    v.map_or("—".into(), |v| format!("{v:.2}%"))
}
fn time(ms: Option<i64>) -> String {
    ms.map_or("—".into(), |t| {
        format!("{}:{:02}.{:03}", t / 60000, t % 60000 / 1000, t % 1000)
    })
}
fn roast_number(k: &str) -> String {
    if let Some(id) = k.strip_prefix('m') {
        format!("HB-{id:0>4}")
    } else {
        k.trim_start_matches('r').to_string()
    }
}
pub(crate) fn coffee_title(r: &Record) -> String {
    let coffee = ["origin", "name", "variety", "process"]
        .iter()
        .map(|x| val(&r.coffee, x))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    if coffee.is_empty() {
        esc(r.profile.as_deref().unwrap_or("Unnamed coffee"))
    } else {
        coffee
    }
}
fn name(k: &str, r: &Record) -> String {
    let kind = if r.source == crate::historical::SOURCE {
        "Entry"
    } else {
        "Roast"
    };
    format!("{} · {kind} {}", coffee_title(r), roast_number(k))
}
pub fn choices(db: &Connection, p: bool) -> Result<Vec<String>> {
    let mut stmt = db
        .prepare(if p {
            "SELECT roast FROM releases ORDER BY released_at DESC"
        } else {
            "SELECT 'r'||id FROM captures ORDER BY started DESC,id DESC"
        })
        .map_err(err)?;
    let mut keys = stmt
        .query_map([], |r| r.get(0))
        .map_err(err)?
        .collect::<rusqlite::Result<Vec<String>>>()
        .map_err(err)?;
    let b = read(db)?;
    keys.extend(
        b.iter()
            .rev()
            .filter(|e| e.kind == "roast" && (!p || release(&b, e.id).is_some()))
            .map(|e| format!("m{}", e.id)),
    );
    Ok(keys)
}
fn published(db: &Connection, k: &str) -> Result<bool> {
    if k.starts_with('m') {
        return Ok(release(&read(db)?, key_id(k, 'm')? as usize).is_some());
    }
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM releases WHERE roast=?)",
        [k],
        |r| r.get(0),
    )
    .map_err(err)
}
fn alignment(a: &str) -> String {
    let mut s = "<label>Align by<select name='align'>".to_string();
    for (k, n) in [
        ("charge", "Charge"),
        ("first", "First crack"),
        ("drop", "Drop"),
    ] {
        write!(
            s,
            "<option value='{k}' {}>{n}</option>",
            if a == k { "selected" } else { "" }
        )
        .unwrap();
    }
    s + "</select></label><button>Compare selected</button>"
}
fn selected(f: &Fields) -> Vec<String> {
    f.keys()
        .filter_map(|k| k.strip_prefix("pick_").map(String::from))
        .collect()
}
fn compare(db: &Connection, q: &Fields, p: bool) -> Result<String> {
    let keys = selected(q);
    check(
        (2..=12).contains(&keys.len()),
        "Choose two to twelve roasts.",
    )?;
    let a = q.get("align").map_or("charge", String::as_str);
    check(
        matches!(a, "charge" | "first" | "drop"),
        "Unknown alignment.",
    )?;
    let mut sets = vec![];
    let mut form = "<form class='actions' action='/overlay'>".to_string();
    let mut link = format!("/overlay?align={a}");
    let mut rows = String::new();
    let mut share = true;
    for k in keys {
        let report = load(db, &k, p)?;
        let r = report.record;
        let analyze = report.notebook.as_ref().is_none_or(|n| n.has_stop());
        let mut heading = name(&k, &r);
        let mut profile = esc(r.profile.as_deref().unwrap_or("—"));
        if let Some(info) = report.notebook {
            write!(
                heading,
                "<br>{} · {}",
                info.status.label(),
                info.verification()
            )
            .unwrap();
            profile = esc(&info.equipment(&r));
            if !info.has_stop() {
                write!(rows,"<tr><td><a href='/roasts/{k}'>{heading}</a></td><td>{profile}</td><td colspan='6'>Archival document · no completed roast established</td></tr>").unwrap();
            } else {
                heading += "<br>Provisional calculations";
            }
        }
        share &= published(db, &k)?;
        write!(form, "<input type='hidden' name='pick_{k}' value='1'>").unwrap();
        write!(link, "&amp;pick_{k}=1").unwrap();
        if analyze {
            write!(rows,"<tr><td><a href='/roasts/{k}'>{}</a></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",heading,profile,time(r.delta("charge","yellow")),time(r.delta("yellow","first")),time(r.delta("first","drop")),pct(r.ratio()),time(r.delta("charge","drop")),pct(r.loss())).unwrap();
        }
        sets.push((k, r));
    }
    form += &alignment(a);
    form += "</form>";
    let mut s = format!(
        "<h1>Roast comparison</h1>{form}<div class='scroll comparisons'><table><tr><th>Roast</th><th>Profile / equipment</th><th>Drying</th><th>Yellow to crack</th><th>Development</th><th>Ratio</th><th>Total</th><th>Loss</th></tr>{rows}</table></div>"
    );
    if share {
        let base = if p {
            String::new()
        } else {
            esc(&crate::env("ARCHIVE_URL", ""))
        };
        write!(
            s,
            "<p><a href=\"{}{link}\">Share published comparison</a> · Uses released snapshots</p>",
            base.trim_end_matches('/')
        )
        .unwrap();
    } else {
        s += "<p>Private comparison. Publish every record to share.</p>";
    }
    if sets
        .iter()
        .any(|(_, r)| r.source == crate::historical::SOURCE)
    {
        s += "<p>Notebook times are presumed elapsed. No instrument curves survive for those entries.</p>";
        sets.retain(|(_, r)| r.source != crate::historical::SOURCE);
    }
    if !sets.is_empty() {
        s += &chart(sets.iter().map(|(k, r)| (k.as_str(), r)).collect(), a)?;
    }
    Ok(s)
}
fn chart(sets: Vec<(&str, &Record)>, a: &str) -> Result<String> {
    let mut s = format!("<div class='scope' data-align='{a}'>");
    let mut any = false;
    for (k, r) in sets {
        if !r.events.contains_key(a) {
            write!(
                s,
                "<p>{} excluded · alignment event unavailable.</p>",
                name(k, r)
            )
            .unwrap();
            continue;
        }
        if !r
            .samples
            .iter()
            .any(|s| s.ms.is_some() && !s.values.is_empty())
        {
            write!(s, "<p>{} · No timed measurements.</p>", name(k, r)).unwrap();
            continue;
        }
        any = true;
        write!(
            s,
            "<template data-key='{k}' data-number='{}' data-label='{}'>{}</template>",
            roast_number(k),
            coffee_title(r),
            esc(&serde_json::to_string(r).map_err(err)?)
        )
        .unwrap();
    }
    if any {
        s += "<div class='instruments'></div><p class='note'>Elapsed time in seconds. RoR uses consecutive bean readings per minute. Gaps or repeated times give no rate. Min* is a turning point estimate. Source units are unverified. Fan settings do not establish airflow.</p>";
    }
    s += "</div>";
    Ok(s)
}
fn notation(ms: Option<i64>) -> String {
    ms.map_or("—".into(), |v| {
        format!("{}:{:02}", v / 60000, v / 1000 % 60)
    })
}
fn notebook_detail(k: &str, p: &Report, n: &crate::historical::Summary, public: bool) -> String {
    let r = &p.record;
    let weight = |w: Option<f64>| w.map_or("—".into(), |v| format!("{v} g"));
    let mut s = format!(
        r#"<div class="chapter"><small><a href="/journal/#historical">Historical Records</a> / Entry {} / <time>{}</time></small><h1>{}</h1></div>
    <div class="archive-note"><small>Historical notebook · {}</small><h2>{}</h2><p>{}</p></div>"#,
        roast_number(k),
        esc(r.started.as_deref().unwrap_or("Undated")),
        coffee_title(r),
        n.verification(),
        n.status.label(),
        if n.has_stop() {
            "A stop or finish was written down. The outcome is unknown."
        } else {
            "Archival document. No completed roast is established."
        }
    );
    s += "<dl>";
    for (key, value) in [
        ("Equipment", esc(&n.equipment(r))),
        ("Green", weight(r.green)),
        ("Roasted", weight(r.roasted)),
        ("First crack", notation(r.events.get("first").copied())),
        ("Second crack", notation(r.events.get("second").copied())),
        ("Stop", notation(r.events.get("drop").copied())),
    ] {
        write!(s, "<div><dt>{key}</dt><dd>{value}</dd></div>").unwrap();
    }
    s += "</dl><p>Dates and times are unverified transcriptions. Times presume elapsed minutes and seconds. A dash marks missing or unresolved information. No sensor readings survive.</p>";
    if n.has_stop() {
        let metrics = [
            ("Development", notation(r.delta("first", "drop"))),
            ("Dev. ratio", pct(r.ratio())),
            ("Weight loss", pct(r.loss())),
        ];
        if metrics.iter().any(|(_, v)| v != "—") {
            s += "<h2>Provisional calculations</h2><dl>";
            for (key, value) in metrics {
                if value != "—" {
                    write!(s, "<div><dt>{key}</dt><dd>{value}</dd></div>").unwrap();
                }
            }
            s += "</dl>";
        }
    }
    for note in [&p.finding, &p.tasting] {
        if !note.is_empty() {
            write!(s, "<p class='observation'>{}</p>", esc(note)).unwrap();
        }
    }
    write!(s, "<p><a href='/roasts/{k}/data.json'>Record JSON</a></p>").unwrap();
    if !public {
        write!(
            s,
            "<p>Private original · <a href='/roasts/{k}/metadata'>Transcription JSON</a></p>"
        )
        .unwrap();
    }
    s
}
pub fn detail(k: &str, p: &Report, public: bool) -> Result<String> {
    if let Some(n) = &p.notebook {
        return Ok(notebook_detail(k, p, n, public));
    }
    let r = &p.record;
    let u = esc(r.weight_unit.as_deref().unwrap_or("source units"));
    let mut s = format!(
        "<div class='chapter'><small><a href=\"/journal/\">Journal</a> / Roast {} / {} / {}</small><h1>{}</h1></div>",
        roast_number(k),
        esc(&r.equipment),
        esc(r.started.as_deref().unwrap_or("—")),
        coffee_title(r)
    );
    if let Some(supplier) = r.coffee.get("supplier") {
        write!(
            s,
            "<p class='source-line'>Sourced from {}</p>",
            esc(supplier)
        )
        .unwrap();
    }
    if !p.finding.is_empty() {
        write!(s, "<p class='observation'>{}</p>", esc(&p.finding)).unwrap();
    }
    s += compact_switch();
    s += "<dl class=summary>";
    for (n, v) in [
        ("Profile", esc(r.profile.as_deref().unwrap_or("—"))),
        ("Green", format!("{} {u}", show(r.green))),
        ("Roasted", format!("{} {u}", show(r.roasted))),
        ("Weight loss", pct(r.loss())),
        ("Drying", time(r.delta("charge", "yellow"))),
        ("Yellow to first crack", time(r.delta("yellow", "first"))),
        ("Development", time(r.delta("first", "drop"))),
        ("Development ratio", pct(r.ratio())),
        ("Total", time(r.delta("charge", "drop"))),
    ] {
        write!(s, "<div><dt>{n}</dt><dd>{v}</dd></div>").unwrap();
    }
    s += "</dl><h2>Bean Telemetry</h2>";
    s += &chart(vec![(k, r)], "charge")?;
    s += "<div class=measurements><dl>";
    for (key, label) in [
        ("charge", "Charge / start"),
        ("turn", "Turning point"),
        ("yellow", "Yellow / dry end"),
        ("first", "First crack"),
        ("second", "Second crack"),
        ("drop", "Drop"),
    ] {
        write!(
            s,
            "<div><dt>{label}</dt><dd>{}</dd></div>",
            time(r.events.get(key).copied())
        )
        .unwrap();
    }
    if let Some(ms) = r.events.get("turn_proxy") {
        write!(
            s,
            "<div><dt>Min* · turning point estimate</dt><dd>{}</dd></div>",
            time(Some(*ms))
        )
        .unwrap();
    }
    s += "</dl><p>Times in min:sec.ms. A dash means unrecorded. Min* marks the lowest measured bean value before yellowing, not a reported event.</p><dl>";
    for key in ["origin", "variety", "process", "producer"] {
        write!(
            s,
            "<div><dt>{key}</dt><dd>{}</dd></div>",
            val(&r.coffee, key)
        )
        .unwrap();
    }
    write!(s,"</dl><p>{} samples · <a href='/roasts/{k}/data.json'>Record JSON</a> · <a href='/roasts/{k}/data.csv'>Raw measurements CSV</a></p>",r.samples.len()).unwrap();
    if !p.tasting.is_empty() {
        write!(
            s,
            "<h2>Ground Truth</h2><p class='observation'>{}</p>",
            esc(&p.tasting)
        )
        .unwrap();
    }
    if !public && k.starts_with('r') {
        write!(s,"<p>Private originals · <a href='/roasts/{k}/metadata'>Metadata JSON</a> · <a href='/roasts/{k}/points'>Sensor JSON</a></p>").unwrap();
    }
    s += "</div>";
    Ok(s)
}
fn inputs(f: &Fields, spec: &str) -> String {
    let mut s = String::new();
    for item in spec.split('|') {
        let (k, label) = item.split_once(' ').unwrap();
        let v = val(f, k);
        if matches!(
            k,
            "notes" | "hypothesis" | "tasting" | "conclusions" | "finding" | "excerpt"
        ) {
            write!(
                s,
                "<label class='wide'>{label}<textarea name='{k}'>{v}</textarea></label>"
            )
            .unwrap();
        } else {
            write!(s, "<label>{label}<input name='{k}' value='{v}'></label>").unwrap();
        }
    }
    s
}
fn weight_inputs(prefix: &str, f: &Fields, r: &Record) -> String {
    let mut s = String::new();
    for (k, n, v) in [
        ("green", "Green", r.green),
        ("roasted", "Roasted", r.roasted),
    ] {
        write!(s,"<label>{n}<input type='number' step='any' min='0' inputmode='decimal' name='{prefix}{k}' placeholder='{}' value='{}'></label>",show(v),val(f,k)).unwrap();
    }
    write!(
        s,
        "<label>Unit<select name='{prefix}unit'><option value=''>Unverified</option>"
    )
    .unwrap();
    for u in ["g", "kg", "oz", "lb"] {
        write!(
            s,
            "<option {}>{u}</option>",
            if val(f, "unit") == u { "selected" } else { "" }
        )
        .unwrap();
    }
    s += "</select></label>";
    s
}
fn weights(db: &Connection) -> Result<String> {
    let mut s="<h1>Batch weights</h1><p>Confirm the unit for both measurements. Leave an override blank to use the original value. Loss is recalculated on save.</p><form method='post' action='/lab/weights'>".to_string();
    for k in choices(db, false)?
        .into_iter()
        .filter(|k| k.starts_with('r'))
        .rev()
    {
        let r = load(db, &k, false)?.record;
        if r.source == crate::historical::SOURCE {
            continue;
        }
        let f = fields(db, &k)?;
        write!(
            s,
            "<div class='weigh'><a href='/roasts/{k}'>{}</a>{}<span>{}</span></div>",
            name(&k, &r),
            weight_inputs(&format!("{k}_"), &f, &r),
            pct(r.loss())
        )
        .unwrap();
    }
    Ok(s + "<button>Save weights</button></form>")
}
pub fn studies_list(db: &Connection) -> Result<Vec<(i64, Fields)>> {
    let mut stmt = db
        .prepare("SELECT id,fields FROM studies ORDER BY id DESC")
        .map_err(err)?;
    stmt.query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))
        .map_err(err)?
        .map(|row| {
            let (id, s) = row.map_err(err)?;
            Ok((id, serde_json::from_str(&s).map_err(err)?))
        })
        .collect()
}
fn belongs(db: &Connection, id: i64, k: &str) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM members WHERE study=? AND roast=?)",
        params![id, k],
        |r| r.get(0),
    )
    .map_err(err)
}
fn edit(db: &Connection, k: &str, r: &Record) -> Result<String> {
    let f = fields(db, k)?;
    let mut s = if r.source == crate::historical::SOURCE {
        format!(
            "<h2>Private notebook notes</h2><form method='post' action='/lab/annotate'><input type='hidden' name='key' value='{k}'>{}<button>Save private notes</button></form>",
            inputs(&f, "hypothesis Hypothesis|notes Observations")
        )
    } else {
        format!(
            "<h2>Lab notes</h2><form method='post' action='/lab/annotate'><input type='hidden' name='key' value='{k}'><div class='grid'>{}</div><p>Weight and turning point entries are operator overrides. Clear to revert to the source.</p><div class='actions'>{}</div><button>Save private notes</button></form>",
            inputs(
                &f,
                "name Coffee|origin Origin|supplier Supplier|producer Producer|variety Variety|process Process|farm Farm|turn Observed turning point (elapsed ms)|hypothesis Hypothesis|notes Observations"
            ),
            weight_inputs("", &f, r)
        )
    };
    s += "<h2>Ground Truth</h2>";
    let mut stmt = db
        .prepare("SELECT fields FROM tastings WHERE roast=? ORDER BY id DESC")
        .map_err(err)?;
    for t in stmt
        .query_map([k], |r| r.get::<_, String>(0))
        .map_err(err)?
    {
        let t: Fields = serde_json::from_str(&t.map_err(err)?).map_err(err)?;
        write!(
            s,
            "<small>{} / {}</small><p class='observation'>{}</p>",
            val(&t, "date"),
            val(&t, "recipe"),
            val(&t, "tasting")
        )
        .unwrap();
    }
    write!(s,"<form method='post' action='/lab/taste'><input type='hidden' name='key' value='{k}'><div class='grid'><label>Tasted<input required type='date' name='date' value='{}'></label>{}</div><button>Save tasting</button></form>",chrono::Local::now().date_naive(),inputs(&Fields::new(),"recipe Brew method & recipe|tasting Tasting observations")).unwrap();
    s += "<h2>Experiments</h2>";
    for (id, f) in studies_list(db)? {
        let member = belongs(db, id, k)?;
        write!(s,"<form method='post' class='actions' action='/lab/join'><input type='hidden' name='id' value='{id}'><input type='hidden' name='key' value='{k}'><a href='/studies?id={id}'>{}</a><button name='action' value='{}'>{}</button></form>",val(&f,"question"),if member{"remove"}else{"add"},if member{"Remove"}else{"Add roast"}).unwrap();
    }
    write!(s,"<p><a href='/studies?pick_{k}=1'>New experiment with this roast</a></p><h2>Publication</h2>").unwrap();
    let mut public = Fields::new();
    if published(db, k)? {
        let prev = load(db, k, true)?;
        public.insert("finding".into(), prev.finding);
        public.insert("excerpt".into(), prev.tasting);
        public.insert(
            "public_profile".into(),
            prev.record.profile.unwrap_or_default(),
        );
        write!(s,"<form method='post' action='/lab/withdraw'><input type='hidden' name='key' value='{k}'><button>Withdraw snapshot</button></form>").unwrap();
    } else {
        s += "<p>Private. No version has been released.</p>";
    }
    if r.source == crate::historical::SOURCE {
        write!(s,"<details><summary>Release a notebook entry</summary><p>Publishes the normalized transcription, equipment and review status. Settings, original documents and private notes stay private.</p><form method='post' action='/lab/publish'><input type='hidden' name='key' value='{k}'>{}<button>Publish entry</button></form></details>",inputs(&public,"finding Public finding (optional)|excerpt Public tasting excerpt")).unwrap();
        return Ok(s);
    }
    write!(s,"<details><summary>Release a public snapshot</summary><p>Publishes the date, source, coffee name, origin, supplier, variety, process, producer, weights, event times and raw measurement values with JSON and CSV downloads. Private notes, vendor files, machine and batch numbers stay private. Later edits require a new release.</p><form method='post' action='/lab/publish'><input type='hidden' name='key' value='{k}'><div class='grid'>{}</div><button>Publish this roast</button></form></details>",inputs(&public,"public_profile Public profile label|finding Public finding (optional)|excerpt Public tasting excerpt")).unwrap();
    Ok(s)
}
fn studies(db: &Connection, q: &Fields) -> Result<String> {
    let mut s = "<div class='head'><h1>Experiments</h1><a href='/studies'>New experiment</a></div>"
        .to_string();
    let id = q
        .get("id")
        .map(|x| x.parse::<i64>())
        .transpose()
        .map_err(err)?
        .unwrap_or(0);
    let mut current = Fields::new();
    for (n, item) in studies_list(db)? {
        write!(
            s,
            "<p><a href='/studies?id={n}'>EX-{n:04} · {}</a></p>",
            val(&item, "question")
        )
        .unwrap();
        if n == id {
            current = item;
        }
    }
    check(id == 0 || !current.is_empty(), "Unknown experiment.")?;
    write!(s,"<form method='post' action='/lab/study'><input type='hidden' name='id' value='{id}'><div class='grid'>{}</div><fieldset><legend>Associated roasts</legend>",inputs(&current,"question Research question|variable Variable being tested|controls Controlled variables|hypothesis Hypothesis|tasting Tasting observations|conclusions Conclusions")).unwrap();
    let mut params = Vec::new();
    for k in choices(db, false)? {
        let checked = belongs(db, id, &k)? || q.contains_key(&format!("pick_{k}"));
        let r = load(db, &k, false)?.record;
        write!(
            s,
            "<label class='choice'><input type='checkbox' name='pick_{k}' {}>{} · {}</label>",
            if checked { "checked" } else { "" },
            name(&k, &r),
            esc(r.profile.as_deref().unwrap_or(&r.equipment))
        )
        .unwrap();
        if checked {
            params.push(format!("pick_{k}=1"));
        }
    }
    s += "</fieldset><button>Save experiment</button></form>";
    if (2..=12).contains(&params.len()) {
        write!(
            s,
            "<a href='/overlay?{}'>Compare these roasts</a>",
            params.join("&amp;")
        )
        .unwrap();
    }
    if id > 0 {
        write!(s,"<h2>Public summary</h2><p>Only the two fields below appear in Lab. Research notes and batch links stay local.</p><form method='post' action='/lab/summary'><input type='hidden' name='id' value='{id}'><label>Public question<input name='question' required value='{}'></label><label>Public findings<textarea name='summary' required>{}</textarea></label><button>Publish summary</button></form>",val(&current,"released_question"),val(&current,"released_summary")).unwrap();
        if current.contains_key("released_summary") {
            write!(s,"<form method='post' action='/lab/unpublish'><input type='hidden' name='id' value='{id}'><button>Withdraw summary</button></form>").unwrap();
        }
    }
    Ok(s)
}
pub async fn write(
    State(a): State<App>,
    Path(action): Path<String>,
    Form(f): Form<Fields>,
) -> Response {
    tokio::task::spawn_blocking(move || {
        let mut db = a.db.lock().unwrap();
        change(&mut db, &action, f)
            .map(|url| crate::operator_redirect(&url).into_response())
            .unwrap_or_else(error)
    })
    .await
    .unwrap()
}
// Bulk changes share the individual release rules. A mixed selection must
// never overwrite the snapshot of a roast that is already public.
fn visibility(tx: &rusqlite::Transaction<'_>, f: &Fields) -> Result<()> {
    let public = match f.get("confirm").map(String::as_str) {
        Some("public") => true,
        Some("private") => false,
        _ => return Err("Confirm the visibility change.".into()),
    };
    let keys = selected(f);
    check(!keys.is_empty(), "Select at least one roast.")?;
    let book = read(tx)?;
    let mut entries = Vec::new();
    for key in keys {
        if key.starts_with('m') {
            let id = key_id(&key, 'm')? as usize;
            find(&book, id, "roast")?;
            if release(&book, id).is_some() != public {
                entries.push(Entry {
                    id: book.len() + entries.len() + 1,
                    kind: if public { "publish" } else { "withdraw" }.into(),
                    fields: Fields::from([("parent".into(), id.to_string())]),
                });
            }
        } else {
            let id = key_id(&key, 'r')?;
            let exists = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM captures WHERE id=?)",
                    [id],
                    |r| r.get(0),
                )
                .map_err(err)?;
            check(exists, "Unknown roast.")?;
            if published(tx, &key)? != public {
                if public {
                    publish(tx, &key, &Fields::new())?;
                } else {
                    tx.execute("DELETE FROM releases WHERE roast=?", [key])
                        .map_err(err)?;
                }
            }
        }
    }
    crate::store::append(tx, book, entries)?;
    Ok(())
}
fn change(db: &mut Connection, action: &str, mut f: Fields) -> Result<String> {
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    if action == "visibility" {
        visibility(&tx, &f)?;
        tx.commit().map_err(err)?;
        return Ok("/".into());
    }
    let key = f.remove("key").unwrap_or_default();
    let mut dest = format!("/roasts/{key}");
    if !matches!(action, "study" | "weights" | "summary" | "unpublish") {
        load(&tx, &key, false)?;
    }
    match action {
        "annotate" => annotate(&tx, &key, f)?,
        "weights" => {
            for field in f.keys().filter_map(|k| k.strip_suffix("_unit")) {
                let mut changes = Fields::new();
                for name in ["green", "roasted", "unit"] {
                    changes.insert(
                        name.into(),
                        f.get(&format!("{field}_{name}"))
                            .ok_or("Incomplete weights.")?
                            .clone(),
                    );
                }
                annotate(&tx, field, changes)?;
            }
            dest = "/weights".into();
        }
        "publish" => publish(&tx, &key, &f)?,
        "withdraw" => {
            tx.execute("DELETE FROM releases WHERE roast=?", [&key])
                .map_err(err)?;
        }
        "taste" => {
            let tasted = date(f.get("date").ok_or("Enter a tasting date.")?)?;
            if let Some(started) = load(&tx, &key, false)?.record.started {
                check(
                    tasted >= date(started.split('T').next().unwrap_or(""))?,
                    "Tasting predates roast.",
                )?;
            }
            check(
                f.get("tasting").is_some_and(|v| !v.trim().is_empty()),
                "Enter observations.",
            )?;
            tx.execute(
                "INSERT INTO tastings(roast,fields) VALUES(?,?)",
                params![key, serde_json::to_string(&f).map_err(err)?],
            )
            .map_err(err)?;
        }
        "join" => {
            let id = f
                .get("id")
                .ok_or("Unknown experiment.")?
                .parse::<i64>()
                .map_err(err)?;
            tx.execute(
                if f.get("action").is_some_and(|v| v == "remove") {
                    "DELETE FROM members WHERE study=? AND roast=?"
                } else {
                    "INSERT OR IGNORE INTO members VALUES(?,?)"
                },
                params![id, key],
            )
            .map_err(err)?;
        }
        "summary" | "unpublish" => {
            let id = f
                .get("id")
                .ok_or("Unknown experiment.")?
                .parse::<i64>()
                .map_err(err)?;
            let changed=if action=="summary"{
                let question=f.get("question").ok_or("Enter a public question.")?;
                let summary=f.get("summary").ok_or("Enter public findings.")?;
                check(!question.trim().is_empty()&&!summary.trim().is_empty(),"Enter both public fields.")?;
                tx.execute("UPDATE studies SET fields=json_set(fields,'$.released_question',?,'$.released_summary',?) WHERE id=?",params![question,summary,id])
            }else{
                tx.execute("UPDATE studies SET fields=json_remove(fields,'$.released_question','$.released_summary') WHERE id=?",[id])
            }.map_err(err)?;
            check(changed == 1, "Unknown experiment.")?;
            dest = format!("/studies?id={id}");
        }
        "study" => {
            let mut id = f
                .remove("id")
                .unwrap_or_default()
                .parse::<i64>()
                .map_err(err)?;
            let keys = selected(&f);
            f.retain(|k, _| !k.starts_with("pick_") && !k.starts_with("released_"));
            if id != 0 {
                let old: String = tx
                    .query_row("SELECT fields FROM studies WHERE id=?", [id], |row| {
                        row.get(0)
                    })
                    .map_err(err)?;
                f.extend(
                    serde_json::from_str::<Fields>(&old)
                        .map_err(err)?
                        .into_iter()
                        .filter(|(key, _)| key.starts_with("released_")),
                );
            }
            check(
                f.get("question").is_some_and(|v| !v.trim().is_empty()),
                "Enter a question.",
            )?;
            let data = serde_json::to_string(&f).map_err(err)?;
            if id == 0 {
                tx.execute("INSERT INTO studies(fields) VALUES(?)", [data])
                    .map_err(err)?;
                id = tx.last_insert_rowid();
            } else {
                check(
                    tx.execute("UPDATE studies SET fields=? WHERE id=?", params![data, id])
                        .map_err(err)?
                        == 1,
                    "Unknown experiment.",
                )?;
                tx.execute("DELETE FROM members WHERE study=?", [id])
                    .map_err(err)?;
            }
            for k in keys {
                load(&tx, &k, false)?;
                tx.execute("INSERT INTO members VALUES(?,?)", params![id, k])
                    .map_err(err)?;
            }
            dest = format!("/studies?id={id}");
        }
        _ => return Err("Unknown operation.".into()),
    }
    tx.commit().map_err(err)?;
    Ok(dest)
}

fn journal_card(
    db: &Connection,
    b: &Book,
    k: &str,
    report: &Report,
    owner: bool,
    offline: bool,
) -> Result<String> {
    let r = &report.record;
    let date = esc(r
        .started
        .as_deref()
        .unwrap_or("—")
        .split('T')
        .next()
        .unwrap_or(""));
    let unit = esc(r.weight_unit.as_deref().unwrap_or("source units"));
    let status = if !owner || published(db, k)? {
        "Published"
    } else {
        "Private"
    };
    let title = coffee_title(r);
    let number = roast_number(k);
    let mut href = format!("/roasts/{k}");
    let mut profile = esc(r.profile.as_deref().unwrap_or(""));
    let notes = if !owner {
        if let Some(id) = k.strip_prefix('m') {
            href = format!("/e/{id}");
        }
        if offline {
            href.push('/');
        }
        esc(&report.finding)
    } else if k.starts_with('m') {
        let id = key_id(k, 'm')? as usize;
        let entry = find(b, id, "roast")?;
        href = format!("/e/{id}");

        profile = esc(entry.get("equipment"));
        esc(entry.get("hypothesis"))
    } else {
        val(&fields(db, k)?, "notes")
    };
    if owner {
        href = format!("/journal/edit{href}");
    }
    let mut kind = "Roast";
    let mut provenance = esc(&r.source);
    if let Some(info) = &report.notebook {
        kind = "Entry";
        profile = esc(&info.equipment(r));
        provenance = "Notebook".into();
    }
    let label = if owner {
        "Select"
    } else if report.notebook.is_some() {
        "Compare"
    } else {
        "Plot"
    };
    let plot = if offline {
        String::new()
    } else {
        format!(
            "<label><input type='checkbox' name='pick_{k}' aria-label='{label} {kind} {number} {title}'>{label}</label>"
        )
    };
    let mut card = format!(
        "<article class='batch-card'><div><small><span class='roast-number'>{kind} no. <span>{number}</span></span> · <span class='record-date'>{}{} · {date}</span></small>{plot}</div><a href='{href}'><h2>{}</h2><strong>{}</strong>",
        provenance,
        r.batch.map(|n| format!(" · Batch {n}")).unwrap_or_default(),
        title,
        profile
    );
    if let Some(supplier) = r.coffee.get("supplier") {
        write!(
            card,
            "<span class='source-line'>Sourced from {}</span>",
            esc(supplier)
        )
        .unwrap();
    }
    let mut analyze = true;
    if let Some(n) = &report.notebook {
        analyze = n.has_stop();
        write!(
            card,
            "<span class='archive-status'>{} · {}{}</span>",
            n.status.label(),
            n.verification(),
            if analyze && (r.loss().is_some() || r.ratio().is_some()) {
                " · Provisional calculations"
            } else {
                ""
            }
        )
        .unwrap();
    }
    card += "<dl>";
    let elapsed = |event| {
        if report.notebook.is_some() {
            notation(r.events.get(event).copied())
        } else {
            time(r.delta("charge", event))
        }
    };
    for (label, value) in [
        (
            if report.notebook.is_some() {
                "Stop"
            } else {
                "Total"
            },
            elapsed("drop"),
        ),
        ("First crack", elapsed("first")),
        ("Dev. ratio", pct(if analyze { r.ratio() } else { None })),
        ("Green", show(r.green)),
        ("Roasted", show(r.roasted)),
        ("Loss", pct(if analyze { r.loss() } else { None })),
    ] {
        let suffix = if matches!(label, "Green" | "Roasted") && value != "—" {
            format!(" {unit}")
        } else {
            String::new()
        };
        write!(card, "<div><dt>{label}</dt><dd>{value}{suffix}</dd></div>").unwrap();
    }
    card += "</dl>";
    if !notes.trim().is_empty() {
        write!(card, "<p>{notes}</p>").unwrap();
    }
    write!(
        card,
        "<div><small>{status}</small><b>View record →</b></div></a></article>"
    )
    .unwrap();
    Ok(card)
}

pub fn journal(db: &Connection, owner: bool, offline: bool) -> Result<String> {
    let b = read(db)?;
    let mut records = Vec::new();
    let mut archived = 0;
    for key in choices(db, !owner)? {
        let report = load(db, &key, !owner)?;
        if report.notebook.is_some() {
            archived += 1;
        }
        let card = journal_card(db, &b, &key, &report, owner, offline)?;
        records.push((report.record.started, card));
    }
    records.sort_by(|a, b| b.0.cmp(&a.0));
    let mut s = String::new();
    let base = if owner { "/journal/edit" } else { "" };
    if owner {
        s += "<div class='owner-links'><a href='/journal/edit/weights'>Batch weights</a><a href='/journal/edit/new'>Log manually</a><a href='/journal/edit/inventory'>Inventory</a><a href='/journal/edit/failures'>Anomalies</a>";
        #[cfg(feature = "roest")]
        {
            s += "<a href='/journal/edit/imports'>Import</a>";
        }
        s += "<a href='/journal/edit/data'>Data</a></div>";
    }
    if records.is_empty() {
        s += if owner {
            "<p>No roasts yet. <a href='/journal/edit/inventory'>Receive a shipment</a> or import roasts.</p>"
        } else {
            "<p>No roasts published yet.</p>"
        };
    } else {
        if archived > 0 {
            write!(s,r#"<div class="archive-switch" hidden><label for="archive-filter">Collection</label><select id="archive-filter"><option value="all">All records ({})</option><option value="historical">Historical Records ({archived})</option><option value="current">Current journal ({})</option></select></div>
            <div class="archive-note" id="historical" hidden><h2>Historical Records</h2>
            <em>Operations documented since 2016. Records declassified in 2026.</em>
            <p>Recently recovered documents establish that thermal processing experiments were conducted as early as April 2016.</p>
            <p>Early operations involved apparatus designated WHIRLY BIRD and BEHMOR.</p>
            <p>Documentation is incomplete. Digitization is ongoing.</p><p>Additional records may exist.</p></div>"#,records.len(),records.len()-archived).unwrap();
        }
        write!(s,"<div class='journal-tools' hidden><input type='search' aria-label='Filter journal' placeholder='Filter by batch, profile, coffee…'><select aria-label='Sort journal'><option>Newest first</option><option>Oldest first</option><option>Profile</option></select><div><button aria-pressed='true'>Cards</button><button aria-pressed='false'>Table</button></div></div><form class='journal' action='{base}/overlay'>").unwrap();
        if owner {
            s += r#"<div class="bulk" hidden>
<label><input type="checkbox" data-all> Select all</label>
<output aria-live="polite">0 selected</output>
<button type="button" data-access="public" disabled>Make public</button>
<button type="button" data-access="private" disabled>Make private</button>
</div>
<dialog aria-labelledby="visibility-title">
<h2 id="visibility-title"></h2><p></p><ul></ul>
<div class="actions"><button type="button" data-cancel>Cancel</button>
<button type="submit" name="confirm" formmethod="post" formaction="/journal/edit/lab/visibility"></button></div>
</dialog>"#;
        }
        s += "<div class='batch-list'>";
        for (_, card) in records {
            s += &card;
        }
        s += "</div><p hidden>No matching roasts.</p>";
        if !offline {
            s += "<div class='actions'>";
            s += &alignment("charge");
            s += "</div>";
        }
        s += "</form>";
        if owner {
            s += &crate::ui::history(&b);
        }
    }
    Ok(s)
}
