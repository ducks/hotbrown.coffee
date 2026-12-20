//! Read-only notebook transport. Only the normalized record and typed summary
//! cross the archive boundary. The original page transcription stays in SQLite.
use crate::{
    model::{Fields, Result, check, date},
    records::{self, Capture, Record},
    store::{self, err},
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

pub const SOURCE: &str = "Historical notebook";

#[derive(clap::Args)]
pub struct Args {
    #[arg(value_enum)]
    action: Action,
    file: PathBuf,
}
#[derive(Clone, Copy, clap::ValueEnum)]
enum Action {
    Validate,
    Preview,
    Import,
    Publish,
}

#[derive(Deserialize)]
struct Transport {
    format: String,
    count: usize,
    captures: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    external: String,
    machine: String,
    record: Record,
    metadata: Value,
    points: Vec<Value>,
    #[serde(default)]
    private_annotations: Fields,
    publication_hint: Hint,
}
#[derive(Deserialize)]
struct Hint {
    status: Status,
    review_required: bool,
    withheld_record_fields: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    StopRecorded,
    Incomplete,
    Failed,
    Postponed,
}
#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Verification {
    NeedsReview,
    TranscribedUnverified,
}
#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Basis {
    Explicit,
    InferredFromNotationAndNotebookContext,
}

#[derive(Serialize, Deserialize)]
pub struct Summary {
    pub status: Status,
    verification_status: Verification,
    equipment_basis: Basis,
}
impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::StopRecorded => "Stop recorded",
            Self::Incomplete => "Incomplete",
            Self::Failed => "Failed",
            Self::Postponed => "Postponed",
        }
    }
}
impl Summary {
    pub fn verification(&self) -> &'static str {
        match self.verification_status {
            Verification::NeedsReview => "Unverified · needs review",
            Verification::TranscribedUnverified => "Unverified transcription",
        }
    }
    pub fn equipment(&self, r: &Record) -> String {
        if self.equipment_basis == Basis::Explicit {
            r.equipment.clone()
        } else {
            format!("{} (inferred)", r.equipment)
        }
    }
    pub fn has_stop(&self) -> bool {
        self.status == Status::StopRecorded
    }
}
pub fn check_equipment(name: &str) -> Result<()> {
    check(
        matches!(name, "Behmor" | "Whirly Bird"),
        "Unknown notebook equipment.",
    )
}

impl Entry {
    fn capture(self) -> Result<(Capture, Summary)> {
        let r = &self.record;
        let m = &self.metadata;
        let info: Summary = serde_json::from_value(m.clone()).map_err(err)?;
        let hint = self.publication_hint;
        check(
            !self.external.trim().is_empty() && m["id"] == self.external,
            "Invalid archival identifier.",
        )?;
        check_equipment(&self.machine)?;
        check(
            r.source == SOURCE && r.equipment == self.machine && m["equipment"] == self.machine,
            "Conflicting source or machine.",
        )?;
        check(
            hint.status == info.status
                && hint.review_required == (info.verification_status == Verification::NeedsReview),
            "Conflicting review status.",
        )?;
        check(
            r.samples.is_empty()
                && self.points.is_empty()
                && r.units.is_empty()
                && r.batch.is_none(),
            "Unexpected notebook telemetry or batch.",
        )?;
        if let Some(d) = &r.started {
            check(
                date(d)?.to_string() == *d && m["date"] == *d,
                "Expected the transcribed calendar date.",
            )?;
        }
        check(
            self.private_annotations
                .keys()
                .all(|k| matches!(k.as_str(), "notes" | "hypothesis")),
            "Only private notes and hypotheses are supported.",
        )?;
        check(
            r.coffee.iter().all(|(k, v)| {
                matches!(
                    k.as_str(),
                    "origin" | "name" | "process" | "variety" | "producer"
                ) && !v.contains(['\n', '\r', '/', '\\'])
                    && !v.contains("libfile_")
                    && !v.contains(&self.external)
            }),
            "Check normalized coffee labels.",
        )?;
        for (key, value) in [("green", r.green), ("roasted", r.roasted)] {
            if let Some(w) = value {
                check(
                    w.is_finite()
                        && w > 0.
                        && r.weight_unit.as_deref() == Some("g")
                        && m[format!("{key}_weight_g")].as_f64() == Some(w),
                    "Invalid normalized weight.",
                )?;
            }
        }
        check(
            r.weight_unit.as_deref().is_none_or(|u| u == "g")
                && r.green.zip(r.roasted).is_none_or(|(g, y)| y <= g),
            "Invalid notebook weight pair.",
        )?;
        for (key, ms) in &r.events {
            let field = match key.as_str() {
                "charge" if *ms == 0 => continue,
                "first" => "first_crack_start_s",
                "second" => "second_crack_start_s",
                "drop" => "roast_end_s",
                _ => return Err("Unknown notebook offset.".into()),
            };
            check(
                *ms >= 0
                    && m["timing"][field]
                        .as_i64()
                        .and_then(|s| s.checked_mul(1000))
                        == Some(*ms),
                "Offset disagrees with transcription.",
            )?;
        }
        check(
            r.events.is_empty() || r.events.get("charge") == Some(&0),
            "Missing elapsed time reference.",
        )?;
        let offsets: Vec<_> = ["charge", "first", "second", "drop"]
            .iter()
            .filter_map(|k| r.events.get(*k))
            .collect();
        check(
            offsets.windows(2).all(|w| w[0] < w[1]),
            "Unresolved event order.",
        )?;
        for field in hint.withheld_record_fields {
            let absent = match field.as_str() {
                "green" => r.green.is_none(),
                "roasted" => r.roasted.is_none(),
                "charge" | "first" | "second" | "drop" => !r.events.contains_key(&field),
                _ => false,
            };
            check(
                absent,
                "Withheld field in normalized record or unknown withholding rule.",
            )?;
        }
        Ok((
            Capture {
                external: self.external,
                machine: self.machine,
                record: self.record,
                metadata: serde_json::to_vec(m).map_err(err)?,
                points: b"[]".to_vec(),
                annotations: self.private_annotations,
            },
            info,
        ))
    }
}
fn parse(bytes: &[u8]) -> Result<Vec<Capture>> {
    let t: Transport = serde_json::from_slice(bytes).map_err(err)?;
    check(
        t.format == "hotbrown-historical-capture-transport-v1"
            && t.count > 0
            && t.count == t.captures.len(),
        "Invalid notebook format or count.",
    )?;
    let mut seen = BTreeSet::new();
    let mut counts = BTreeMap::new();
    let mut result = Vec::new();
    for (i, e) in t.captures.into_iter().enumerate() {
        check(
            seen.insert(e.external.clone()),
            "Duplicate archival ID in file.",
        )?;
        let (c, info) = e
            .capture()
            .map_err(|msg| format!("Entry {}: {msg}", i + 1))?;
        *counts.entry(info.status).or_insert(0) += 1;
        result.push(c);
    }
    println!("{} validated entries", result.len());
    for (status, count) in counts {
        println!("{}: {count}", status.label());
    }
    Ok(result)
}

pub fn check_existing(db: &Connection, c: &Capture) -> Result<Option<i64>> {
    let row=db.query_row("SELECT id,record,raw_metadata,raw_samples,machine FROM captures WHERE source=? AND external_id=?",params![SOURCE,c.external],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,Vec<u8>>(2)?,r.get::<_,Vec<u8>>(3)?,r.get::<_,String>(4)?))).optional().map_err(err)?;
    if let Some((id, record, metadata, points, machine)) = row {
        check(
            record == serde_json::to_string(&c.record).map_err(err)?
                && metadata == c.metadata
                && points == c.points
                && machine == c.machine,
            "Archival ID conflicts with an existing transcription.",
        )?;
        Ok(Some(id))
    } else {
        Ok(None)
    }
}
pub fn run(args: Args) -> Result<()> {
    let items = parse(&std::fs::read(args.file).map_err(err)?)?;
    let path = crate::env("DB_PATH", "hotbrown.sqlite");
    match args.action {
        Action::Validate => (),
        Action::Preview => {
            let db = if std::path::Path::new(&path).exists() {
                Some(
                    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
                        .map_err(err)?,
                )
            } else {
                None
            };
            for c in items {
                let existing = match &db {
                    Some(db) => check_existing(db, &c)?.is_some(),
                    None => false,
                };
                let info: Summary = serde_json::from_slice(&c.metadata).map_err(err)?;
                println!(
                    "{} · {} · {} · {} · {} · {} · {}",
                    c.external,
                    c.record.started.as_deref().unwrap_or("undated"),
                    info.equipment(&c.record),
                    c.record
                        .coffee
                        .values()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" / "),
                    info.status.label(),
                    info.verification(),
                    if existing { "present" } else { "new" }
                );
            }
        }
        Action::Import => {
            let mut db = store::open(&path)?;
            let rows = records::insert(&mut db, items)?;
            let new = rows.iter().filter(|(_, new)| *new).count();
            println!(
                "{new} imported privately, {} already present",
                rows.len() - new
            );
        }
        Action::Publish => {
            let mut db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
                .map_err(err)?;
            let tx = db
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                .map_err(err)?;
            let mut n = 0;
            for c in items {
                let id =
                    check_existing(&tx, &c)?.ok_or("Import all entries before publication.")?;
                let key = format!("r{id}");
                if !tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM releases WHERE roast=?)",
                        [&key],
                        |r| r.get::<_, bool>(0),
                    )
                    .map_err(err)?
                {
                    records::publish(&tx, &key, &Fields::new())?;
                    n += 1;
                }
            }
            tx.commit().map_err(err)?;
            println!("{n} new notebook releases");
        }
    }
    Ok(())
}
