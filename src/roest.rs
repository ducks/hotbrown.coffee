//! Only this adapter knows ROEST transport, source keys or profile structure.
use crate::{
    model::{Result, check, date},
    records::{self, Point, Record},
    store::err,
};
use chrono::NaiveDate;
use clap::Args;
use roest_rs::{api::Api, dataset::Capture, model::Roast};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};
#[derive(Clone, Args, Default)]
pub struct Scope {
    #[arg(long)]
    pub machine: u64,
    #[arg(long)]
    pub batches: Option<String>,
    #[arg(long)]
    pub since: Option<NaiveDate>,
    #[arg(long)]
    pub until: Option<NaiveDate>,
    #[arg(long)]
    pub id: Option<u64>,
    #[arg(long, env = "ROEST_ARCHIVE")]
    pub archive: Option<PathBuf>,
    #[arg(long)]
    pub live: bool,
}
pub struct Source {
    api: Option<Api>,
    dir: PathBuf,
    hashes: BTreeMap<String, String>,
}
fn verified(
    dir: &std::path::Path,
    hashes: &BTreeMap<String, String>,
    key: &str,
) -> Result<Vec<u8>> {
    let b = std::fs::read(dir.join(key)).map_err(|_| "Archive file unavailable.")?;
    check(
        hashes.get(key) == Some(&format!("{:x}", Sha256::digest(&b))),
        "Archive checksum mismatch.",
    )?;
    Ok(b)
}
impl Source {
    pub fn open(s: &Scope) -> Result<Self> {
        if let Some(dir) = s.archive.as_ref().filter(|_| !s.live) {
            let raw = std::fs::read(dir.join("manifest.json"))
                .map_err(|_| "Cannot read the configured archive.")?;
            let manifest: serde_json::Value = serde_json::from_slice(&raw).map_err(err)?;
            check(
                manifest["source"] == "roest" && manifest["schema"] == 1,
                "Expected ROEST schema 1.",
            )?;
            let hashes: BTreeMap<String, String> =
                serde_json::from_value(manifest["sha256"].clone()).map_err(err)?;
            for key in hashes.keys() {
                check(
                    key.split('/')
                        .all(|p| !p.is_empty() && p != ".." && p != "."),
                    "Invalid manifest path.",
                )?;
                verified(dir, &hashes, key)?;
            }
            Ok(Self {
                dir: dir.clone(),
                hashes,
                api: None,
            })
        } else {
            Ok(Self {
                dir: PathBuf::new(),
                hashes: BTreeMap::new(),
                api: Some(Api::from_env().map_err(
                    |_| "Configure ROEST_TOKEN_FILE on the server or use a local archive.",
                )?),
            })
        }
    }
    pub async fn list(&self, s: &Scope) -> Result<Vec<Roast>> {
        check(s.machine > 0, "Select a machine.")?;
        if let (Some(a), Some(b)) = (s.since, s.until) {
            check(a <= b, "Check date order.")?;
        }
        let batches = s.batches.as_deref().map(parse_batches).transpose()?;
        let mut data = vec![];
        if let Some(api) = &self.api {
            let mut next = None;
            for _ in 0..crate::env("ROEST_MAX_PAGES", "30")
                .parse::<usize>()
                .map_err(err)?
            {
                let page = api
                    .logs(s.machine, next.as_deref())
                    .await
                    .map_err(|_| "ROEST listing failed. Check server access.")?
                    .value;
                data.extend(page.results.into_iter().map(|l| l.normalize()));
                next = page.next;
                if next.is_none() {
                    break;
                }
            }
            check(
                next.is_none() && !data.is_empty(),
                "Listing incomplete or empty. Check ROEST_MAX_PAGES.",
            )?;
        } else {
            data = serde_json::from_slice(&verified(&self.dir, &self.hashes, "roasts.json")?)
                .map_err(err)?;
        }
        data.retain(|r| {
            r.machine_id == s.machine.to_string()
                && s.id.is_none_or(|id| r.id == id.to_string())
                && batches
                    .as_ref()
                    .is_none_or(|b| r.batch.is_some_and(|n| b.contains(&n)))
                && s.since
                    .is_none_or(|d| r.start.is_some_and(|t| t.date_naive() >= d))
                && s.until
                    .is_none_or(|d| r.start.is_some_and(|t| t.date_naive() <= d))
        });
        data.sort_by_key(|r| r.batch);
        Ok(data)
    }
    pub async fn fetch(&self, selected: &[&Roast]) -> Result<Vec<records::Capture>> {
        check(!selected.is_empty(), "Select at least one roast.")?;
        let mut out = vec![];
        for expected in selected {
            let id = expected.id.parse::<u64>().map_err(err)?;
            let c = if let Some(api) = &self.api {
                Capture::fetch(api, id)
                    .await
                    .map_err(|_| "Could not read the selected roast.")?
            } else {
                let c = Capture::replay(&self.dir.join("raw"), id)
                    .map_err(|_| "Invalid ROEST capture.")?;
                for (key, raw) in [
                    (format!("raw/{id}.json"), &c.log),
                    (format!("raw/{id}-points.json"), &c.points),
                ] {
                    check(
                        self.hashes.get(&key) == Some(&format!("{:x}", Sha256::digest(raw))),
                        "Capture checksum mismatch.",
                    )?;
                }
                c
            };
            check(
                c.roast.id == expected.id
                    && c.roast.machine_id == expected.machine_id
                    && c.roast.batch == expected.batch
                    && c.roast.start == expected.start,
                "Roast changed after selection. Preview again.",
            )?;
            out.push(convert(c));
        }
        Ok(out)
    }
}
pub fn parse_batches(spec: &str) -> Result<BTreeSet<u64>> {
    let mut set = BTreeSet::new();
    for part in spec.split(',') {
        let (a, b) = part
            .trim()
            .split_once('-')
            .unwrap_or((part.trim(), part.trim()));
        let (a, b) = (
            a.parse::<u64>().map_err(err)?,
            b.parse::<u64>().map_err(err)?,
        );
        check(
            b >= a && b - a < 1000 && set.len() < 1000,
            "Invalid or excessively large range.",
        )?;
        set.extend(a..=b);
    }
    Ok(set)
}
fn convert(c: Capture) -> records::Capture {
    let m = c.roast;
    let mut r = Record {
        source: "ROEST".into(),
        batch: m.batch,
        equipment: format!("ROEST · {}", m.machine_id),
        started: m.start.map(|t| t.to_rfc3339()),
        profile: m.profile_name.or(m.profile_id),
        green: m.green_weight,
        roasted: m.roasted_weight,
        ..Record::default()
    };
    if let Some(name) = m.coffee_name {
        r.coffee.insert("name".into(), name);
    }
    for key in ["origin", "variety", "producer", "process", "farm"] {
        if let Some(value) = m.coffee[key].as_str() {
            r.coffee.insert(key.into(), value.into());
        }
    }
    for (k, t) in [
        ("charge", m.start),
        ("yellow", m.dry_end),
        ("first", m.first_crack.or(m.first_crack_event)),
        ("drop", m.drop),
        ("end", m.end),
    ] {
        if let Some((t, start)) = t.zip(m.start) {
            r.events.insert(k.into(), (t - start).num_milliseconds());
        }
    }
    for s in c.samples {
        let mut p = Point {
            ms: s.elapsed_ms,
            ..Point::default()
        };
        let base = [
            ("Bean", s.bean_temperature),
            ("Environment", s.environmental_temperature),
            ("Inlet", s.inlet_temperature),
            ("Drum", s.drum_temperature),
            ("Target", s.target_temperature),
            ("RoR", s.bean_rise_per_minute),
            ("Heater", s.heater_power),
            ("Fan", s.fan),
            ("Airflow", s.airflow),
            ("Drum speed", s.drum_rpm),
            ("Pressure", s.air_pressure),
            ("Crack", s.crack.as_f64()),
            ("Event code", s.event_type.as_f64()),
        ];
        for (name, v) in base {
            if let Some(v) = v.filter(|x| x.is_finite()) {
                let unit = match name {
                    "Drum speed" => "rpm",
                    "RoR" => "source/min",
                    _ => "source",
                };
                r.units.insert(name.into(), unit.into());
                p.values.insert(name.into(), v);
            }
        }
        for (name, val) in s.channels {
            if let Some(v) = val.as_f64() {
                let name = if base.iter().any(|(k, _)| *k == name) {
                    format!("extra/{name}")
                } else {
                    name
                };
                r.units.insert(name.clone(), "source".into());
                p.values.insert(name, v);
            }
        }
        r.samples.push(p);
    }
    records::Capture {
        record: r,
        external: m.id,
        machine: m.machine_id,
        metadata: c.log,
        points: c.points,
        annotations: Default::default(),
    }
}
pub fn scope(f: &crate::Fields) -> Result<Scope> {
    let get = |k: &str| f.get(k).filter(|s| !s.trim().is_empty());
    let archive = match get("source").map(String::as_str) {
        Some("archive") => Some(
            std::env::var_os("ROEST_ARCHIVE")
                .ok_or("Configure ROEST_ARCHIVE on the server.")?
                .into(),
        ),
        Some("live") => None,
        _ => return Err("Choose a source.".into()),
    };
    Ok(Scope {
        live: archive.is_none(),
        archive,
        machine: get("machine")
            .ok_or("Enter machine number.")?
            .parse()
            .map_err(err)?,
        batches: get("batches").cloned(),
        since: get("since").map(|s| date(s)).transpose()?,
        until: get("until").map(|s| date(s)).transpose()?,
        id: None,
    })
}
