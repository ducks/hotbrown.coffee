use crate::{env, model::*, plot::plot};
use std::fmt::Write;
fn roaster() -> String {
    env("ROASTER", "ROEST sample roaster")
}
fn today() -> String {
    chrono::Local::now().date_naive().to_string()
}
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub fn page(title: &str, body: String, public: bool) -> String {
    let mut body = body;
    if !public {
        body = body
            .replace("href='/", "href='/journal/edit/")
            .replace("href='/journal/edit/'", "href='/journal/'")
            .replace("action='/", "action='/journal/edit/");
        if matches!(
            title,
            "Inventory" | "Anomalies" | "Data" | "Import" | "Weights"
        ) {
            let mut links = String::from("<div class='owner-links'>");
            for (path, label) in [
                ("weights", "Batch weights"),
                ("new", "Log manually"),
                ("inventory", "Inventory"),
                ("failures", "Anomalies"),
                #[cfg(feature = "roest")]
                ("imports", "Import"),
                ("data", "Data"),
            ] {
                let active = if title == label {
                    " aria-current='page'"
                } else {
                    ""
                };
                write!(links, "<a href='/journal/edit/{path}'{active}>{label}</a>").unwrap();
            }
            body = links + "</div>" + &body;
        }
    }
    crate::site::workspace(title, &body, public)
}
fn fields(spec: &str, source: Option<&Entry>) -> String {
    let mut html = String::new();
    for item in spec.split('|') {
        let (key, label) = item.split_once(' ').unwrap();
        let req = if key.contains('*') { "required" } else { "" };
        let k = key.trim_matches(['*', '+', '#', '@']);
        let mut val = source.map_or("", |e| e.get(k)).to_owned();
        if k == "date" {
            val = today();
        }
        if k == "equipment" && val.is_empty() {
            val = roaster();
        }
        let value = esc(&val);
        let star = if req.is_empty() { "" } else { " *" };
        if key.contains('+') {
            write!(html,"<label class='wide'>{label}{star}<textarea name='{k}' {req} rows='{}'>{value}</textarea></label>",if k=="trace"{7}else{3}).unwrap();
        } else {
            let ty = if key.contains('#') {
                "number min=0"
            } else if key.contains('@') {
                "date"
            } else {
                "text"
            };
            write!(
                html,
                "<label>{label}{star}<input type={ty} name='{k}' value='{value}' {req}></label>"
            )
            .unwrap();
        }
    }
    html
}
fn form(kind: &str, id: usize, inputs: String, action: &str) -> String {
    format!(
        "<form method='post' action='/save/{kind}'><input type='hidden' name='parent' value='{id}'><div class='grid'>{inputs}</div><button>{action}</button></form>"
    )
}
fn detail(title: &str, content: String) -> String {
    format!("<details><summary>{title}</summary>{content}</details>")
}
fn facts(e: &Entry, spec: &str) -> String {
    let mut s = "<dl>".to_string();
    for field in spec.split('|') {
        let (k, label) = field.split_once(' ').unwrap();
        let v = e.get(k);
        if !v.is_empty() {
            write!(s, "<div><dt>{label}</dt><dd>{}</dd></div>", esc(v)).unwrap();
        }
    }
    s + "</dl>"
}
fn lot_name(l: &Entry) -> String {
    esc(&[l.get("origin"), l.get("region"), l.get("farm")]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · "))
}
fn inventory_header(roasted: bool, action: &str) -> String {
    let mut s = format!(
        "<div class='head'><h1>Inventory</h1>{action}</div><nav class='stock-tabs' aria-label='Inventory' hx-boost='true'>"
    );
    for (url, label, active) in [
        ("/inventory", "Green", !roasted),
        ("/inventory/roasted", "Roasted", roasted),
    ] {
        let current = if active { " aria-current='page'" } else { "" };
        write!(s, "<a href='{url}'{current}>{label}</a>").unwrap();
    }
    s + "</nav>"
}

fn green(b: &Book) -> String {
    let mut s = inventory_header(false, "<a class='btn' href='/new'>Log a roast</a>");
    let shipment = form(
        "lot",
        0,
        fields(
            "origin* Origin|region Region|farm Farm|producer Producer|variety Variety|process Processing method|elevation Elevation (m)|harvest Harvest year|purchase@ Purchase date|supplier Supplier|price Purchase price & currency|grams#* Received (g)|supplier_notes+ Supplier tasting notes|notes+ Personal observations",
            None,
        ),
        "Receive shipment",
    );
    s += &format!(
        "<details {}><summary>Receive a shipment</summary>{shipment}</details>",
        if b.is_empty() { "open" } else { "" }
    );
    for l in b.iter().rev().filter(|e| e.kind == "lot") {
        s += &detail(
            &format!(
                "G-{:04} &nbsp; {} · {} g left",
                l.id,
                lot_name(l),
                l.remaining(b)
            ),
            facts(
                l,
                "grams Received (g)|producer Producer|variety Variety|process Process|elevation Elevation (m)|harvest Harvest|purchase Purchased|supplier Supplier|price Cost|supplier_notes Supplier notes|notes Observations",
            ),
        );
    }
    s
}
fn new_roast(b: &Book, profile: Option<&Entry>) -> Result<String> {
    let source = profile.map(|p| find(b, p.parent(), "roast")).transpose()?;
    let mut opts = String::new();
    for l in b.iter().filter(|e| e.kind == "lot" && e.remaining(b) > 0) {
        write!(
            opts,
            "<option value='{}' {}>G-{:04} · {} · {} g</option>",
            l.id,
            if source.is_some_and(|e| e.parent() == l.id) {
                "selected"
            } else {
                ""
            },
            l.id,
            lot_name(l),
            l.remaining(b)
        )
        .unwrap();
    }
    if opts.is_empty() {
        return Ok("<h1>Log a roast</h1><p>Receive some green coffee before charging the drum.</p><a class='btn' href='/inventory'>Receive shipment</a>".into());
    }
    let mut s = format!(
        "<h1>Log a roast</h1><p>Required fields carry an asterisk. Leave unobserved values blank.</p><form method='post' action='/save/roast'><div class='grid'><label class='wide'>Green lot *<select name='parent'>{opts}</select></label>"
    );
    if let Some(p) = profile {
        write!(s,"<input type='hidden' name='profile' value='{}'><p class='wide'>Profile · {}. Change the proposed setup below. Record fresh measurements.</p>",p.id,esc(p.get("name"))).unwrap();
    }
    s += &fields(
        "date@* Roast date|equipment* Roaster|config Equipment settings|preheat Preheat conditions|charge#* Charge (g)|target Intended outcome",
        source,
    );
    s += &fields("hypothesis+ Hypothesis", profile);
    s += "</div><h2>Observation log</h2><p>One row per reading, in elapsed seconds. Use <code>seconds, °C, power or fan change</code>. Leave the middle column empty for an adjustment alone. Enter measured temperatures only.</p><div class='grid'>";
    s += &fields(
        "sensor Temperature source / probe|trace+ Measurements and adjustments|yellow# Yellowing (s)|first# First crack (s)|second# Second crack (s)|drop#* Drop / total duration (s)|yield#* Final weight (g)|storage Storage|notes+ Observations|failure+ Anomaly · describe any failure or unexpected result",
        None,
    );
    s += "</div><button>Save experiment</button></form>";
    Ok(s)
}
pub fn register(b: &Book, path: &str, public: bool) -> String {
    let mut rows = String::new();
    let mut count = 0;
    let mut runs: Vec<_> = b
        .iter()
        .filter(|r| {
            r.kind == "roast"
                && (!public || release(b, r.id).is_some())
                && (path != "/failures" || failed(b, r))
        })
        .collect();
    runs.sort_by_key(|r| (r.get("date"), r.id));
    for r in runs.iter().rev() {
        let lot = &b[r.parent() - 1];
        let id = r.id;
        count += 1;
        let mut note = if public {
            esc(release(b, id).unwrap().get("finding"))
        } else if path == "/brown" {
            format!(
                "{} g left · {} days from roast · {}",
                r.remaining(b),
                (date(&today()).unwrap() - date(r.get("date")).unwrap()).num_days(),
                esc(r.get("storage"))
            )
        } else if path == "/failures" {
            esc(r.get("failure"))
                + &children(b, id, "review")
                    .map(|x| esc(x.get("failure")))
                    .collect::<Vec<_>>()
                    .join(" ")
        } else {
            esc(r.get("hypothesis"))
        };
        if !public && release(b, id).is_some() {
            note.insert_str(0, "Published · ");
        }
        write!(rows,"<a class='row' href='/e/{id}'><span>HB-{id:04}<br>{}</span><div><strong>{}</strong><p>{note}</p></div><span>{} g<br>{} drop</span><span>{:.1}% loss</span></a>",r.get("date"),lot_name(lot),r.n("yield"),clock(r.n("drop")),r.loss()).unwrap();
    }
    let title = if public {
        "Lab archive"
    } else {
        match path {
            "/failures" => "Anomalies",
            _ => "Manual roasts",
        }
    };
    let action = if public {
        ""
    } else if b.is_empty() {
        "<a class='btn' href='/inventory'>Receive shipment</a>"
    } else {
        "<a class='btn' href='/new'>Log a roast</a>"
    };
    let mut s = if path == "/brown" {
        inventory_header(true, action)
    } else {
        format!("<div class='head'><h1>{title}</h1>{action}</div>")
    };
    if public {
        s += "<p class='lead'>Making coffee. Collecting evidence.</p>";
    }
    if path == "/failures" {
        s += "<p>Equipment failures, surprises and other contributions to science.</p>";
    }
    if count == 0 {
        s += if public {
            "<p>No reports released yet. Further research required.</p>"
        } else if path == "/failures" {
            "<p>No failures documented. Suspicious.</p>"
        } else if path == "/brown" {
            "<p>Saved roasts will appear here with their resting time and remaining weight.</p>"
        } else {
            "<section><small>Protocol / Getting started</small><h2>From green bean to evidence.</h2><p>Receive a shipment under Inventory → Green. Weigh out a charge and log a roast. After resting, return to its experiment number to taste the coffee and write a Roast Mortem.</p></section>"
        };
    } else {
        write!(
            s,
            "<div class='rule'>Register / {count} records · newest first</div>{rows}"
        )
        .unwrap();
    }
    if public {
        s += &format!(
            "<section id='method'><small>About the lab</small><h2>The pursuit of better brown.</h2><p>Hot Brown is a home roasting notebook. Each report follows a lot of green coffee through heat, weight loss and a cup test. The current instrument is a {}. Records may include manual entries and imported readings. A missing measurement stays missing.</p><p>Development runs from first crack to drop. Weight loss is the fraction of the initial charge lost during roasting. Neither number can tell you how it tasted.</p></section>",
            esc(&roaster())
        );
    }
    s
}
fn failed(b: &Book, r: &Entry) -> bool {
    !r.get("failure").is_empty()
        || children(b, r.id, "review").any(|x| !x.get("failure").is_empty())
}
fn report(b: &Book, r: &Entry, other: Option<&Entry>, public: bool) -> String {
    let l = &b[r.parent() - 1];
    let mut s = format!(
        "<small>Experiment HB-{:04} / {}</small><h1>{}</h1>",
        r.id,
        r.get("date"),
        lot_name(l)
    );
    if public && let Some(p) = release(b, r.id) {
        s += &facts(p, "finding Finding|excerpt Ground Truth|recipe Profile");
    }
    s += &facts(l, "variety Variety|process Process");
    write!(s,"<dl><div><dt>Charge</dt><dd>{} g</dd></div><div><dt>Yield</dt><dd>{} g</dd></div><div><dt>Weight loss</dt><dd>{:.1}%</dd></div></dl>",r.n("charge"),r.n("yield"),r.loss()).unwrap();
    if !public {
        s += &facts(
            r,
            "equipment Roaster|config Settings|preheat Preheat|sensor Temperature source|target Target|hypothesis Hypothesis|notes Observations|failure Anomaly|storage Storage",
        );
        if let Some(o) = other {
            write!(
                s,
                "<p>Comparison with HB-{:04} · {:.1}% loss · {} total</p>",
                o.id,
                o.loss(),
                clock(o.n("drop"))
            )
            .unwrap();
        }
    }
    s += &plot(r, other, !public);
    s
}
fn dossier(b: &Book, r: &Entry, other: Option<&Entry>) -> String {
    let id = r.id;
    let mut s = report(b, r, other, false);
    let mut links = String::new();
    for o in b.iter().rev().filter(|e| e.kind == "roast" && e.id != id) {
        write!(
            links,
            "<p><a href='/compare/{id}/{}'>HB-{:04} · {} · {}</a></p>",
            o.id,
            o.id,
            o.get("date"),
            lot_name(&b[o.parent() - 1])
        )
        .unwrap();
    }
    if !links.is_empty() {
        s += &detail("Compare batches", links);
    }
    if let Ok(p) = find(b, r.n("profile") as usize, "profile") {
        write!(
            s,
            "<p><a href='/compare/{id}/{}'>Compare with profile · {}</a></p>",
            p.parent(),
            esc(p.get("name"))
        )
        .unwrap();
    }
    s += &detail(
        "Save as profile",
        form(
            "profile",
            id,
            fields(
                "name* Profile name|hypothesis+ Proposed change and hypothesis",
                None,
            ),
            "Save reference",
        ),
    );
    write!(s, "<h2>Roasted inventory · {} g left</h2>", r.remaining(b)).unwrap();
    s += &detail(
        "Record coffee used",
        form(
            "use",
            id,
            fields("grams#* Used (g)|reason Purpose", None),
            "Deduct weight",
        ),
    );
    for u in children(b, id, "use") {
        s += &facts(u, "grams Used (g)|reason Purpose");
    }
    s += "<h2>Ground Truth</h2>";
    for t in children(b, id, "taste") {
        write!(
            s,
            "<small>Day {} / {}</small>",
            (date(t.get("date")).unwrap() - date(r.get("date")).unwrap()).num_days(),
            t.get("date")
        )
        .unwrap();
        s += &facts(
            t,
            "method Method|recipe Recipe|grind Grind|water Water (°C)|ratio Ratio|acidity Acidity|sweetness Sweetness|body Body|bitterness Bitterness|aroma Aroma|flavor Flavors|assessment Assessment|notes Notes",
        );
    }
    s += &detail(
        "Record a tasting",
        format!(
            "<p>Rate intensity from 1 to 5. Record coffee used separately in the roasted inventory section above.</p>{}",
            form(
                "taste",
                id,
                fields(
                    "date@* Tasting date|method* Brew method|recipe Recipe|grind Grind setting|water Water (°C)|ratio Coffee / water ratio|acidity# Acidity|sweetness# Sweetness|body# Body|bitterness# Bitterness|aroma# Aroma|flavor Flavor descriptors|assessment* Overall assessment|notes+ Tasting notes",
                    None
                ),
                "Save tasting"
            )
        ),
    );
    s += "<h2>Roast Mortem</h2>";
    s += &facts(r, "hypothesis Original hypothesis");
    for m in children(b, id, "review") {
        s += &facts(
            m,
            "actual Outcome|good Worked|bad Went wrong|taste Taste|next Next trial|failure Anomaly",
        );
    }
    s += &detail(
        "Write a retrospective",
        form(
            "review",
            id,
            fields(
                "actual+* What actually happened?|good+ What went well?|bad+ What went wrong?|taste+ How did it taste?|next+ What should change next time?|failure+ Add to Anomalies by describing an unexpected result",
                None,
            ),
            "Save Roast Mortem",
        ),
    );
    s += "<h2>Publication</h2>";
    let published = release(b, id);
    if published.is_some() {
        s += "<p>Published in the archive.</p>";
        s += &form("withdraw", id, String::new(), "Withdraw report");
    }
    let mut preview = report(b, r, None, true);
    preview += "<p>Only the report above and the public text below appear in the archive. Updating replaces the previous public text.</p>";
    preview += &form(
        "publish",
        id,
        fields(
            "finding+ Public finding (optional)|excerpt+ Selected tasting excerpt|recipe+ Public roast profile",
            published,
        ),
        "Publish to archive",
    );
    s += &detail("Preview and publish", preview);
    s
}
pub fn render(b: &Book, path: &str, public: bool) -> Result<String> {
    let parts: Vec<_> = path.trim_matches('/').split('/').collect();
    let (title, body) = match parts.as_slice() {
        [""] => ("Journal", register(b, path, public)),
        ["e", id] => {
            let r = find(b, number(id)? as usize, "roast")?;
            if public {
                check(release(b, r.id).is_some(), "Unavailable")?;
                ("Report", report(b, r, None, true))
            } else {
                ("Experiment", dossier(b, r, None))
            }
        }
        _ if public => return Err("Unavailable".into()),
        ["compare", a, c] => (
            "Comparison",
            dossier(
                b,
                find(b, number(a)? as usize, "roast")?,
                Some(find(b, number(c)? as usize, "roast")?),
            ),
        ),
        ["inventory"] | ["green"] => ("Inventory", green(b)),
        ["inventory", "roasted"] | ["brown"] => ("Inventory", register(b, "/brown", false)),
        ["failures"] => ("Anomalies", register(b, path, false)),
        ["new"] => ("Log a roast", new_roast(b, None)?),
        ["new", id] => (
            "Log a roast",
            new_roast(b, Some(find(b, number(id)? as usize, "profile")?))?,
        ),
        ["profiles"] => {
            let mut s="<h1>Profiles</h1><p>Save a reference from an experiment to repeat its setup with fresh readings.</p>".to_string();
            for p in b.iter().rev().filter(|e| e.kind == "profile") {
                let r = &b[p.parent() - 1];
                write!(s,"<section><h2>{}</h2><a href='/e/{}'>Reference HB-{:04}</a>{}{}<a class='btn' href='/new/{}'>Clone setup</a></section>",esc(p.get("name")),r.id,r.id,facts(r,"equipment Equipment|config Settings|preheat Preheat|charge Charge (g)"),facts(p,"hypothesis Hypothesis"),p.id).unwrap();
            }
            ("Profiles", s)
        }
        ["data"] => (
            "Data",
            format!(
                "<h1>Journal data</h1><p>These legacy exports cover the manual journal only, including private records and purchase details. Use a full SQLite backup for imports, experiment collections and releases.</p><a class='btn' href='/export.json'>Export JSON</a> <a class='btn' href='/export.csv'>Export CSV</a><h2>Restore</h2><p>Paste a full export into an empty journal. Publication decisions are restored too.</p>{}",
                form(
                    "import",
                    0,
                    fields("data+* JSON or CSV", None),
                    "Restore journal"
                )
            ),
        ),
        _ => return Err("Record unavailable.".into()),
    };
    Ok(page(title, body, public))
}

pub fn history(b: &Book) -> String {
    let mut runs: Vec<_> = b.iter().filter(|r| r.kind == "roast").collect();
    runs.sort_by_key(|r| (r.get("date"), r.id));
    if runs.len() > 1 {
        let mut trend = String::from(
            "<p>Oldest first. Each bar shows the portion of the charged mass lost, on a scale from 0 to 100%.</p>",
        );
        for r in &runs {
            write!(trend,"<a class='trend' href='/e/{}'><span>{}<br>HB-{:04}</span><svg aria-hidden='true'><rect height='100%' width='{:.3}%'/></svg>{:.1}%</a>",r.id,r.get("date"),r.id,r.loss(),r.loss()).unwrap();
        }
        return detail("Weight loss history", trend);
    }
    String::new()
}
