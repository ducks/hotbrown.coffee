//! Machine-independent measurements. Sequence is the position in the source array.
use crate::{
    model::*,
    store::{err, read},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Point {
    pub ms: Option<i64>,
    pub values: BTreeMap<String, f64>,
}
#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Record {
    pub source: String,
    pub equipment: String,
    pub batch: Option<u64>,
    pub started: Option<String>,
    pub profile: Option<String>,
    pub green: Option<f64>,
    pub roasted: Option<f64>,
    pub weight_unit: Option<String>,
    pub events: BTreeMap<String, i64>,
    pub units: Fields,
    pub samples: Vec<Point>,
    pub coffee: Fields,
}
pub struct Capture {
    pub external: String,
    pub machine: String,
    pub record: Record,
    pub metadata: Vec<u8>,
    pub points: Vec<u8>,
    pub annotations: Fields,
}
pub fn insert(db: &mut Connection, items: Vec<Capture>) -> Result<Vec<(i64, bool)>> {
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    let mut result = vec![];
    for c in items {
        let r = &c.record;
        let changed=tx.execute("INSERT INTO captures(source,external_id,machine,batch,started,profile,record,raw_metadata,raw_samples) VALUES(?,?,?,?,?,?,?,?,?) ON CONFLICT(source,external_id) DO NOTHING",
 params![r.source,c.external,c.machine,r.batch,r.started,r.profile,serde_json::to_string(r).map_err(err)?,c.metadata,c.points]).map_err(err)?;
        let id=tx.query_row("SELECT id FROM captures WHERE source=? AND external_id=? AND machine=? AND batch IS ?",params![r.source,c.external,c.machine,r.batch],|row|row.get(0)).map_err(|_|"Source identity conflict.")?;
        if changed == 1 && !c.annotations.is_empty() {
            annotate(&tx, &format!("r{id}"), c.annotations)?;
        } else if changed == 0 && r.source == crate::historical::SOURCE {
            crate::historical::check_existing(&tx, &c)?;
        }
        result.push((id, changed == 1));
    }
    tx.commit().map_err(err)?;
    Ok(result)
}
pub fn fields(db: &Connection, key: &str) -> Result<Fields> {
    let s: Option<String> = db
        .query_row("SELECT fields FROM annotations WHERE roast=?", [key], |r| {
            r.get(0)
        })
        .optional()
        .map_err(err)?;
    s.map(|t| serde_json::from_str(&t).map_err(err))
        .unwrap_or_else(|| Ok(Fields::new()))
}
pub fn manual(book: &Book, id: usize, public: bool) -> Result<Record> {
    let e = find(book, id, "roast")?;
    let lot = find(book, e.parent(), "lot")?;
    let mut r = Record {
        source: "Manual".into(),
        equipment: if public {
            "Manual".into()
        } else {
            e.get("equipment").into()
        },
        green: Some(e.n("charge") as f64),
        roasted: Some(e.n("yield") as f64),
        weight_unit: Some("g".into()),
        started: Some(e.get("date").into()),
        ..Record::default()
    };
    for k in ["origin", "variety", "process", "farm"] {
        r.coffee.insert(k.into(), lot.get(k).into());
    }
    r.events.insert("charge".into(), 0);
    for k in ["yellow", "first", "second", "drop"] {
        if e.n(k) > 0 {
            r.events.insert(k.into(), i64::from(e.n(k)) * 1000);
        }
    }
    let mut prev = None;
    for row in e.readings()? {
        if let Some(t) = row.temp {
            let mut v = BTreeMap::from([("Bean".into(), t)]);
            if let Some((s, last)) = prev {
                v.insert("RoR".into(), (t - last) * 60. / f64::from(row.sec - s));
            }
            prev = Some((row.sec, t));
            r.samples.push(Point {
                ms: Some(i64::from(row.sec) * 1000),
                values: v,
            });
        }
    }
    r.units.insert("Bean".into(), "°C".into());
    r.units.insert("RoR".into(), "°C/min".into());
    Ok(r)
}
pub fn key_id(key: &str, prefix: char) -> Result<i64> {
    let id = key
        .strip_prefix(prefix)
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|n| *n > 0)
        .ok_or("Invalid record number.")?;
    check(key == format!("{prefix}{id}"), "Invalid record number.")?;
    Ok(id)
}
#[derive(Serialize, Deserialize, Default)]
pub struct Report {
    pub record: Record,
    pub finding: String,
    pub tasting: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notebook: Option<crate::historical::Summary>,
}
pub fn load(db: &Connection, key: &str, public: bool) -> Result<Report> {
    if key.starts_with('m') {
        let id = key_id(key, 'm')? as usize;
        let b = read(db)?;
        let p = release(&b, id);
        check(!public || p.is_some(), "Unavailable")?;
        return Ok(Report {
            record: manual(&b, id, public)?,
            notebook: None,
            finding: p.map_or("", |e| e.get("finding")).into(),
            tasting: p.map_or("", |e| e.get("excerpt")).into(),
        });
    }
    let id = key_id(key, 'r')?;
    if public {
        let s: String = db
            .query_row("SELECT snapshot FROM releases WHERE roast=?", [key], |r| {
                r.get(0)
            })
            .map_err(err)?;
        return serde_json::from_str(&s).map_err(err);
    }
    let s: String = db
        .query_row("SELECT record FROM captures WHERE id=?", [id], |r| r.get(0))
        .map_err(err)?;
    let mut r: Record = serde_json::from_str(&s).map_err(err)?;
    if r.source == crate::historical::SOURCE {
        // The archival projection always comes from the capture, never an operator override.
        let raw: Vec<u8> = db
            .query_row(
                "SELECT raw_metadata FROM captures WHERE id=?",
                [id],
                |row| row.get(0),
            )
            .map_err(err)?;
        let notebook = serde_json::from_slice(&raw).map_err(err)?;
        return Ok(Report {
            record: r,
            notebook: Some(notebook),
            ..Report::default()
        });
    }
    let f = fields(db, key)?;
    for k in [
        "name", "origin", "variety", "process", "producer", "farm", "supplier",
    ] {
        if let Some(v) = f.get(k).filter(|v| !v.is_empty()) {
            r.coffee.insert(k.into(), v.clone());
        }
    }
    if let Some(unit) = f.get("unit").filter(|s| !s.is_empty()) {
        r.weight_unit = Some(unit.clone());
    }
    if let Some(v) = f.get("green").and_then(|s| s.parse().ok()) {
        r.green = Some(v);
    }
    if let Some(v) = f.get("roasted").and_then(|s| s.parse().ok()) {
        r.roasted = Some(v);
    }
    if let Some(v) = f.get("turn").and_then(|s| s.parse().ok()) {
        r.events.insert("turn".into(), v);
    }
    if !r.events.contains_key("turn")
        && let Some(ms) = r.minimum_before_yellow()
    {
        r.events.insert("turn_proxy".into(), ms);
    }
    Ok(Report {
        record: r,
        ..Report::default()
    })
}
pub fn annotate(db: &Connection, key: &str, mut f: Fields) -> Result<()> {
    key_id(key, 'r')?;
    let report = load(db, key, false)?;
    let mut saved = fields(db, key)?;
    f.retain(|k, _| {
        matches!(
            k.as_str(),
            "name"
                | "origin"
                | "variety"
                | "process"
                | "producer"
                | "farm"
                | "supplier"
                | "unit"
                | "green"
                | "roasted"
                | "notes"
                | "hypothesis"
                | "turn"
        )
    });
    saved.extend(f);
    check(
        saved
            .get("unit")
            .is_none_or(|s| matches!(s.as_str(), "" | "g" | "kg" | "oz" | "lb")),
        "Unknown unit.",
    )?;
    for k in ["green", "roasted"] {
        if let Some(s) = saved.get(k).filter(|s| !s.is_empty()) {
            check(
                s.parse::<f64>()
                    .is_ok_and(|v| v.is_finite() && v >= 0. && (k != "green" || v > 0.)),
                "Check weight.",
            )?;
            check(
                saved
                    .get("unit")
                    .is_some_and(|v| matches!(v.as_str(), "g" | "kg" | "oz" | "lb")),
                "Confirm the shared weight unit first.",
            )?;
        }
    }
    if let Some(t) = saved.get("turn").filter(|t| !t.is_empty()) {
        check(
            t.parse::<i64>()
                .is_ok_and(|x| x >= 0 && report.record.events.get("drop").is_none_or(|d| x <= *d)),
            "Check turning point in milliseconds.",
        )?;
    }
    let original: String = db
        .query_row(
            "SELECT record FROM captures WHERE id=?",
            [key_id(key, 'r')?],
            |row| row.get(0),
        )
        .map_err(err)?;
    let base: Record = serde_json::from_str(&original).map_err(err)?;
    let weight = |k: &str, raw| saved.get(k).and_then(|s| s.parse::<f64>().ok()).or(raw);
    if let Some((green, roasted)) = weight("green", base.green).zip(weight("roasted", base.roasted))
    {
        check(roasted <= green, "Final weight exceeds starting weight.")?;
    }
    db.execute(
        "INSERT OR REPLACE INTO annotations VALUES(?,?)",
        params![key, serde_json::to_string(&saved).map_err(err)?],
    )
    .map_err(err)?;
    Ok(())
}
pub fn publish(db: &Connection, key: &str, f: &Fields) -> Result<()> {
    key_id(key, 'r')?;
    let mut p = load(db, key, false)?;
    p.finding = f.get("finding").cloned().unwrap_or_default();
    p.tasting = f.get("excerpt").cloned().unwrap_or_default();
    // Free-form machine metadata, comments, setup, profile identifiers and purchase details stay private.
    p.record.coffee.retain(|k, _| {
        matches!(
            k.as_str(),
            "name" | "origin" | "producer" | "process" | "variety" | "supplier"
        )
    });
    p.record.profile = f.get("public_profile").filter(|s| !s.is_empty()).cloned();
    if p.notebook.is_some() {
        crate::historical::check_equipment(&p.record.equipment)?;
        p.record.profile = None;
    } else {
        p.record.equipment = p.record.source.clone();
    }
    p.record.batch = None;
    p.record.started = p.record.started.map(|s| s.chars().take(10).collect());
    p.record.units.retain(|name, _| public_channel(name));
    for row in &mut p.record.samples {
        row.values.retain(|name, _| public_channel(name));
    }
    db.execute(
        "INSERT OR REPLACE INTO releases(roast,snapshot) VALUES(?,?)",
        params![key, serde_json::to_string(&p).map_err(err)?],
    )
    .map_err(err)?;
    Ok(())
}
fn public_channel(k: &str) -> bool {
    matches!(
        k,
        "Bean"
            | "Environment"
            | "Drum"
            | "Inlet"
            | "Target"
            | "Heater"
            | "Fan"
            | "Airflow"
            | "Drum speed"
            | "Pressure"
            | "RoR"
            | "Crack"
            | "Event code"
            | "pcb_temperature"
            | "pcb_humidity"
    ) || ["rtd", "tc"].iter().any(|prefix| {
        k.strip_prefix(prefix)
            .is_some_and(|s| s.parse::<u16>().is_ok())
    })
}
impl Record {
    // Only a measured trough between charge and dry end, never a sensor event.
    fn minimum_before_yellow(&self) -> Option<i64> {
        let start = *self.events.get("charge")?;
        let stop = *self.events.get("yellow")?;
        let readings = self
            .samples
            .iter()
            .filter_map(|p| Some((p.ms?, *p.values.get("Bean")?)))
            .filter(|(t, _)| *t >= start && *t <= stop);
        let (ms, value) = readings.clone().min_by(|a, b| a.1.total_cmp(&b.1))?;
        let before = readings.clone().any(|(t, v)| t < ms && v > value);
        let after = readings.clone().any(|(t, v)| t > ms && v > value);
        (before && after).then_some(ms)
    }
    pub fn loss(&self) -> Option<f64> {
        let g = self.green?;
        (g > 0.).then_some(100. * (g - self.roasted?) / g)
    }
    pub fn delta(&self, a: &str, b: &str) -> Option<i64> {
        self.events
            .get(b)?
            .checked_sub(*self.events.get(a)?)
            .filter(|s| *s >= 0)
    }
    pub fn ratio(&self) -> Option<f64> {
        let total = self.delta("charge", "drop")?;
        (total > 0).then_some(100. * self.delta("first", "drop")? as f64 / total as f64)
    }
    pub fn csv(&self) -> Result<Vec<u8>> {
        let mut out = csv::Writer::from_writer(vec![]);
        let keys: Vec<_> = self.units.keys().collect();
        let mut head = vec!["sequence".to_string(), "elapsed_ms".to_string()];
        head.extend(keys.iter().map(|k| format!("{} [{}]", k, self.units[*k])));
        out.write_record(head).map_err(err)?;
        for (i, p) in self.samples.iter().enumerate() {
            let mut row = vec![i.to_string(), p.ms.map_or(String::new(), |v| v.to_string())];
            row.extend(
                keys.iter()
                    .map(|k| p.values.get(*k).map_or(String::new(), |v| v.to_string())),
            );
            out.write_record(row).map_err(err)?;
        }
        out.into_inner().map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_bounded_minimum_is_a_turning_point_candidate() {
        let mut r = Record::default();
        r.events.insert("charge".into(), 0);
        r.events.insert("yellow".into(), 3000);
        for (ms, v) in [(0, 180.), (1000, 145.), (2000, 101.)] {
            r.samples.push(Point {
                ms: Some(ms),
                values: BTreeMap::from([("Bean".into(), v)]),
            });
        }
        assert_eq!(r.minimum_before_yellow(), None);
        r.samples.push(Point {
            ms: Some(3000),
            values: BTreeMap::from([("Bean".into(), 120.)]),
        });
        assert_eq!(r.minimum_before_yellow(), Some(2000));
        r.events.remove("yellow");
        assert_eq!(r.minimum_before_yellow(), None);
    }
    #[test]
    fn missing_mass_and_crack_are_unknown() {
        let mut r = Record {
            green: Some(50.),
            ..Record::default()
        };
        r.events.insert("charge".into(), 0);
        r.events.insert("drop".into(), 300500);
        assert!(r.ratio().is_none() && r.loss().is_none());
        r.events.insert("first".into(), 270450);
        r.roasted = Some(42.5);
        assert_eq!(r.ratio(), Some(10.));
        assert_eq!(r.loss(), Some(15.));
    }
}
