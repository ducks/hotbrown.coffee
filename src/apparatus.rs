//! The register is a projection of published records, never of the capture table.
use crate::{
    lab,
    model::{Entry, Result, release},
    records::{self, Report},
    store,
    ui::esc,
};
use rusqlite::Connection;
use serde::Deserialize;
use std::{fmt::Write, sync::LazyLock};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Apparatus {
    id: String,
    path: String,
    name: String,
    aliases: Vec<String>,
    class: String,
    status: String,
    label: String,
    specs: Vec<(String, String)>,
    history: Vec<String>,
    accent: Option<String>,
    photo: Option<Photo>,
    #[serde(default)]
    maintenance: Vec<String>,
    #[serde(default)]
    references: Vec<(String, String)>,
}
#[derive(Deserialize)]
struct Photo {
    url: String,
    alt: String,
    caption: String,
}
static REGISTER: LazyLock<Vec<Apparatus>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../static/site/apparatus.json"))
        .expect("valid apparatus register")
});
pub fn paths() -> impl Iterator<Item = &'static str> {
    REGISTER.iter().map(|a| a.path.as_str())
}
fn identify(label: &str) -> Option<&'static Apparatus> {
    REGISTER.iter().find(|a| {
        [&a.id, &a.name]
            .into_iter()
            .chain(&a.aliases)
            .any(|alias| alias.eq_ignore_ascii_case(label.trim()))
    })
}
pub fn selector(previous: Option<&Entry>, failed: bool) -> String {
    let mut s = String::from(
        "<label>Public apparatus<select name='apparatus'><option value=''>Unlisted</option>",
    );
    for a in REGISTER.iter() {
        let selected = if previous.is_some_and(|p| p.get("apparatus") == a.id) {
            " selected"
        } else {
            ""
        };
        write!(
            s,
            "<option value='{}'{selected}>{} · {}</option>",
            a.id,
            a.id,
            esc(&a.name)
        )
        .unwrap();
    }
    s += "</select></label>";
    if failed {
        s += "<p>This entry has a recorded anomaly. It can be listed as a document only.</p>";
    } else {
        let checked = if previous.is_some_and(|p| p.get("measured") == "yes") {
            " checked"
        } else {
            ""
        };
        write!(s,"<label><input type='checkbox' name='measured' value='yes'{checked}> Include this completed roast in public apparatus statistics</label>").unwrap();
    }
    s
}

struct Row {
    key: String,
    report: Report,
    eligible: bool,
}
impl Row {
    fn date(&self) -> Option<&str> {
        self.report
            .record
            .started
            .as_deref()
            .map(|s| s.split('T').next().unwrap_or(s))
    }
    fn status(&self) -> String {
        if let Some(n) = &self.report.notebook {
            format!("{} · {}", n.status.label(), n.verification())
        } else if self.eligible {
            esc(&self.report.record.source)
        } else {
            "Document only".into()
        }
    }
}
fn published(db: &Connection) -> Result<Vec<(&'static Apparatus, Row)>> {
    let book = store::read(db)?;
    let mut rows = vec![];
    for key in lab::choices(db, true)? {
        let report = records::load(db, &key, true)?;
        let (label, eligible) = if let Some(id) = key.strip_prefix('m') {
            let Some(p) = release(&book, id.parse().map_err(store::err)?) else {
                continue;
            };
            (p.get("apparatus"), p.get("measured") == "yes")
        } else {
            (
                report.record.equipment.as_str(),
                report.notebook.as_ref().map_or_else(
                    || report.record.delta("charge", "drop").is_some_and(|d| d > 0),
                    |n| n.has_stop(),
                ),
            )
        };
        if let Some(a) = identify(label) {
            rows.push((
                a,
                Row {
                    key,
                    report,
                    eligible,
                },
            ));
        }
    }
    rows.sort_by(|a, b| b.1.date().cmp(&a.1.date()).then(a.1.key.cmp(&b.1.key)));
    Ok(rows)
}
fn tab(html: &mut String, path: &str, label: &str, active: &str) {
    let current = if path == active {
        " aria-current='page'"
    } else {
        ""
    };
    write!(html, "<a href='/{path}/'{current}>{}</a>", esc(label)).unwrap();
}
pub fn page(db: &Connection, path: &str, offline: bool) -> Result<String> {
    let mut tabs = String::new();
    tab(&mut tabs, "equipment", "Overview", path);
    for a in REGISTER.iter() {
        tab(&mut tabs, &a.path, &a.name, path);
    }
    let all = published(db)?;
    let (title, description, html) = if path == "equipment" {
        let mut s = String::from(
            r#"<div class="chapter"><small>Department inventory</small><h1>Apparatus register</h1></div>
        <p class="apparatus-lead">From a $20 popcorn popper to a professional ROEST sample roaster.</p>
        <div class="apparatus-index">"#,
        );
        for a in REGISTER.iter() {
            let count = all.iter().filter(|(item, _)| item.id == a.id).count();
            write!(s,"<a href='/{}/'><span class='designation'>{}</span><h2>{}</h2><span class='apparatus-class'>{}<small>{}</small></span><span class='plate-count'>{count:02}<small>Records</small></span><span aria-hidden='true'>↗</span></a>",a.path,a.id,esc(&a.name),esc(&a.class),esc(&a.status)).unwrap();
        }
        s += "</div><p class='apparatus-lead'>Further equipment acquisitions are anticipated.</p>";
        ("Equipment".into(),"Apparatus register for the Whirly Bird, Behmor and ROEST, with published roast records and measurement coverage.".into(),s)
    } else {
        let a = REGISTER
            .iter()
            .find(|a| a.path == path)
            .ok_or("Unknown apparatus")?;
        let rows: Vec<_> = all
            .into_iter()
            .filter(|(item, _)| item.id == a.id)
            .map(|(_, r)| r)
            .collect();
        (
            format!("{} · {}", a.name, a.id),
            format!(
                "{} — {}. History, specifications and published records.",
                a.label, a.class
            ),
            detail(a, &rows, offline),
        )
    };
    Ok(include_str!("../static/site/equipment.html")
        .replace("<!--path-->", path)
        .replace("<!--title-->", &esc(&title))
        .replace("<!--description-->", &esc(&description))
        .replace("<!--tabs-->", &tabs)
        .replace("<!--register-->", &html))
}

fn detail(a: &Apparatus, rows: &[Row], offline: bool) -> String {
    let mut s = format!(
        "<div class='apparatus-head'><div><small>{} apparatus</small><h1>{}</h1><p>{} · {}</p></div><div class='designation'>{}</div></div><div class='apparatus-body'><article>",
        esc(&a.status),
        esc(&a.name),
        esc(&a.label),
        esc(&a.class),
        a.id
    );
    if let Some(photo) = &a.photo {
        write!(
            s,
            "<figure><img src='{}' alt='{}'><figcaption>{}</figcaption></figure>",
            esc(&photo.url),
            esc(&photo.alt),
            esc(&photo.caption)
        )
        .unwrap();
    }
    for p in &a.history {
        write!(s, "<p>{}</p>", esc(p)).unwrap();
    }
    let recovered = rows
        .iter()
        .filter(|row| row.report.notebook.is_some())
        .count();
    if recovered > 0 {
        write!(s,"<p>The published archive contains <strong>{recovered}</strong> recovered notebook {} for this apparatus.</p>",if recovered==1{"entry"}else{"entries"}).unwrap();
    }
    if let Some(accent) = &a.accent {
        write!(s, "<em>{}</em>", esc(accent)).unwrap();
    }
    if !a.maintenance.is_empty() {
        s += "<h2>Maintenance and modifications</h2>";
        for p in &a.maintenance {
            write!(s, "<p>{}</p>", esc(p)).unwrap();
        }
    }
    s += "</article><aside><h2>Specifications</h2><dl>";
    for (k, v) in [
        ("Designation", &a.id),
        ("Classification", &a.class),
        ("Operational status", &a.status),
    ]
    .into_iter()
    .chain(a.specs.iter().map(|(k, v)| (k.as_str(), v)))
    {
        write!(s, "<div><dt>{}</dt><dd>{}</dd></div>", esc(k), esc(v)).unwrap();
    }
    let dated: Vec<_> = rows.iter().filter_map(Row::date).collect();
    if let (Some(first), Some(last)) = (dated.last(), dated.first()) {
        write!(s,"<div><dt>Earliest record</dt><dd>{}</dd></div><div><dt>Latest record</dt><dd>{}</dd></div><div><dt>Dated records</dt><dd>{} / {}</dd></div>",esc(first),esc(last),dated.len(),rows.len()).unwrap();
    }
    s += "</dl>";
    for (text, url) in &a.references {
        write!(s, "<a href='{}'>{} ↗</a>", esc(url), esc(text)).unwrap();
    }
    s += "</aside></div>";
    if rows.is_empty() {
        s += "<p class='apparatus-lead'>No published records yet.</p>";
        return s;
    }
    s += &statistics(rows);
    write!(
        s,
        "<div class='ledger'><h2>Published records <small>{:02}</small></h2>",
        rows.len()
    )
    .unwrap();
    for row in rows {
        let slash = if offline { "/" } else { "" };
        let r = &row.report.record;
        let number = &row.key[1..];
        let link = if row.key.starts_with('m') {
            format!("/e/{number}{slash}")
        } else {
            format!("/roasts/{}{slash}", row.key)
        };
        let prefix = if row.key.starts_with('m') {
            "HB-"
        } else {
            "№ "
        };
        write!(s,"<a href='{link}'><span class='mono'>{prefix}{number}</span><time>{}</time><strong>{}</strong><span>{}</span></a>",esc(row.date().unwrap_or("Undated")),lab::coffee_title(r),row.status()).unwrap();
    }
    s + "</div>"
}

#[derive(Default)]
struct Metrics {
    green: Vec<f64>,
    duration: Vec<f64>,
    loss: Vec<f64>,
    first: Vec<f64>,
    development: Vec<f64>,
    ratio: Vec<f64>,
}
fn metrics(rows: &[Row]) -> Metrics {
    let mut m = Metrics::default();
    for row in rows.iter().filter(|r| r.eligible) {
        let r = &row.report.record;
        if r.weight_unit.as_deref() == Some("g") {
            m.green.extend(r.green.filter(|x| *x > 0.));
            m.loss
                .extend(r.loss().filter(|x| (0.0..=100.0).contains(x)));
        }
        let interval = |a, b| r.delta(a, b).filter(|t| *t > 0).map(|t| t as f64 / 1000.);
        m.duration.extend(interval("charge", "drop"));
        m.first.extend(interval("charge", "first"));
        m.development.extend(interval("first", "drop"));
        m.ratio
            .extend(r.ratio().filter(|x| (0.0..=100.0).contains(x)));
    }
    m.green.sort_by(f64::total_cmp);
    m
}
fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}
fn elapsed(v: &[f64]) -> String {
    let t = mean(v).round() as u64;
    format!("{}:{:02}", t / 60, t % 60)
}
fn percent(v: &[f64]) -> String {
    format!("{:.2}%", mean(v))
}
fn statistics(rows: &[Row]) -> String {
    let m = metrics(rows);
    let mut body = String::new();
    let mut add = |label: &str, v: &[f64], format: fn(&[f64]) -> String| {
        if !v.is_empty() {
            write!(
                body,
                "<tr><th scope='row'>{label}</th><td>{}</td><td>{} / {}</td></tr>",
                format(v),
                v.len(),
                rows.len()
            )
            .unwrap();
        }
    };
    add("Recorded green total", &m.green, |v| {
        format!("{:.1} g", v.iter().sum::<f64>())
    });
    add("Median batch weight", &m.green, |v| {
        format!("{:.1} g", (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.)
    });
    add("Mean duration", &m.duration, elapsed);
    add("Mean first crack", &m.first, elapsed);
    add("Mean development", &m.development, elapsed);
    add("Mean development ratio", &m.ratio, percent);
    add("Mean weight loss", &m.loss, percent);
    if body.is_empty() {
        return body;
    }
    let mut note = String::from(
        "Coverage counts contributing records out of all published entries. Times are minutes and seconds.",
    );
    if rows.iter().any(|r| r.report.notebook.is_some()) {
        note += " Notebook calculations are provisional. Only entries with a recorded stop contribute. A stop does not establish success. Unresolved measurements are omitted.";
    }
    format!(
        "<div class='apparatus-stats'><div><h2>Measurements</h2><p>{note}</p></div><table><thead><tr><th>Metric</th><th>Value</th><th>Coverage</th></tr></thead><tbody>{body}</tbody></table></div>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifiers_paths_and_aliases_are_unambiguous() {
        let mut paths = std::collections::BTreeSet::new();
        for a in REGISTER.iter() {
            assert!(paths.insert(&a.path));
            assert!(a.path.starts_with("equipment/") && !a.path.ends_with('/'));
            for label in [&a.id, &a.name].into_iter().chain(&a.aliases) {
                assert!(std::ptr::eq(identify(label).unwrap(), a));
            }
        }
        assert_eq!(identify("ROEST L100 Ultra").unwrap().id, "RS-01");
        assert_eq!(identify("L200 Ultra").unwrap().id, "RS-01");
        assert!(identify("Behmor with private setup text").is_none());
    }
    #[test]
    fn independent_coverage_and_order_statistics() {
        let rows = [(100., true), (80., true), (1000., false)]
            .into_iter()
            .map(|(g, eligible)| {
                let mut report = Report::default();
                report.record.green = Some(g);
                report.record.weight_unit = Some("g".to_string());
                if g == 100. {
                    report.record.roasted = Some(85.);
                }
                Row {
                    key: String::new(),
                    report,
                    eligible,
                }
            })
            .collect::<Vec<_>>();
        let html = statistics(&rows);
        assert!(html.contains("180.0 g</td><td>2 / 3"));
        assert!(html.contains("90.0 g</td><td>2 / 3"));
        assert!(html.contains("15.00%</td><td>1 / 3"));
        assert!(!html.contains("Mean duration"));
    }
}
