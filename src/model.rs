use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub type Result<T> = std::result::Result<T, String>;
pub type Fields = BTreeMap<String, String>;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: usize,
    pub kind: String,
    pub fields: Fields,
}
pub type Book = Vec<Entry>;
pub fn date(s: &str) -> Result<NaiveDate> {
    s.parse().map_err(|_| "Enter a valid date.".into())
}
pub fn number(s: &str) -> Result<u32> {
    s.parse::<u32>()
        .ok()
        .filter(|n| *n <= 10_000_000)
        .ok_or_else(|| "Use whole numbers from 0 to 10000000.".into())
}
pub fn clock(s: u32) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}
pub fn check(ok: bool, msg: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(msg.into()) }
}
pub struct Reading {
    pub sec: u32,
    pub temp: Option<f64>,
    pub setting: String,
}
impl Entry {
    pub fn get(&self, k: &str) -> &str {
        self.fields.get(k).map(String::as_str).unwrap_or("")
    }
    pub fn n(&self, k: &str) -> u32 {
        number(self.get(k)).unwrap_or(0)
    }
    pub fn parent(&self) -> usize {
        self.n("parent") as usize
    }
    pub fn loss(&self) -> f64 {
        100. * (1. - self.n("yield") as f64 / self.n("charge") as f64)
    }
    pub fn readings(&self) -> Result<Vec<Reading>> {
        let mut rows: Vec<Reading> = vec![];
        for line in self.get("trace").lines().filter(|s| !s.trim().is_empty()) {
            let mut parts = line.splitn(3, ',').map(str::trim);
            let sec = number(parts.next().unwrap())?;
            check(
                sec <= self.n("drop") && rows.last().is_none_or(|r| r.sec < sec),
                "Use increasing seconds up to drop.",
            )?;
            let temp = match parts.next().unwrap_or("") {
                "" => None,
                s => Some(
                    s.parse::<f64>()
                        .ok()
                        .filter(|t| (-273.15..=2000.).contains(t))
                        .ok_or("Check the temperature in °C.")?,
                ),
            };
            let setting = parts.next().unwrap_or("").to_string();
            check(
                temp.is_some() || !setting.is_empty(),
                "Enter a temperature or adjustment for each time.",
            )?;
            rows.push(Reading { sec, temp, setting });
        }
        Ok(rows)
    }
    pub fn remaining(&self, b: &Book) -> u32 {
        let (start, kind, key) = if self.kind == "lot" {
            ("grams", "roast", "charge")
        } else {
            ("yield", "use", "grams")
        };
        self.n(start) - children(b, self.id, kind).map(|x| x.n(key)).sum::<u32>()
    }
    pub fn validate(&self, b: &Book) -> Result<()> {
        check(self.id == b.len() + 1, "Expected consecutive IDs.")?;
        let need = |keys: &str| -> Result<()> {
            for k in keys.split_whitespace() {
                check(!self.get(k).trim().is_empty(), &format!("Missing {k}."))?;
            }
            Ok(())
        };
        let positive = |k| {
            check(
                number(self.get(k))? > 0,
                "Quantity or duration must be positive.",
            )
        };
        let parent = |kind| find(b, self.parent(), kind);
        match self.kind.as_str() {
            "lot" => {
                need("origin")?;
                positive("grams")?;
                if !self.get("purchase").is_empty() {
                    date(self.get("purchase"))?;
                }
            }
            "roast" => {
                let lot = parent("lot")?;
                need("equipment")?;
                date(self.get("date"))?;
                positive("charge")?;
                positive("drop")?;
                check(
                    self.n("charge") <= lot.remaining(b),
                    "Insufficient green coffee.",
                )?;
                check(
                    number(self.get("yield"))? <= self.n("charge"),
                    "Yield exceeds charge.",
                )?;
                let mut prev = 0;
                for k in ["yellow", "first", "second", "drop"] {
                    if !self.get(k).is_empty() {
                        let t = number(self.get(k))?;
                        check(t >= prev && t > 0, "Check milestone order.")?;
                        prev = t;
                    }
                }
                self.readings()?;
                if !self.get("profile").is_empty() {
                    find(b, self.n("profile") as usize, "profile")?;
                }
            }
            "use" => {
                positive("grams")?;
                check(
                    self.n("grams") <= parent("roast")?.remaining(b),
                    "Insufficient roasted coffee.",
                )?;
            }
            "taste" => {
                check(
                    date(self.get("date"))? >= date(parent("roast")?.get("date"))?,
                    "Tasting predates roast.",
                )?;
                need("method assessment")?;
                for k in ["acidity", "sweetness", "body", "bitterness", "aroma"] {
                    if !self.get(k).is_empty() {
                        check((1..=5).contains(&number(self.get(k))?), "Rate from 1 to 5.")?;
                    }
                }
            }
            "review" => {
                parent("roast")?;
                need("actual")?;
            }
            "profile" => {
                parent("roast")?;
                need("name")?;
            }
            "publish" | "withdraw" => {
                let roast = parent("roast")?;
                if self.kind == "publish" && self.get("measured") == "yes" {
                    check(
                        !failed(b, roast),
                        "Exclude anomalous entries from apparatus calculations.",
                    )?;
                }
            }
            _ => return Err("Unknown record type.".into()),
        }
        Ok(())
    }
}
pub fn find<'a>(b: &'a Book, id: usize, kind: &str) -> Result<&'a Entry> {
    b.get(id.wrapping_sub(1))
        .filter(|x| x.kind == kind)
        .ok_or("Record unavailable.".into())
}
pub fn children<'a>(
    b: &'a Book,
    id: usize,
    kind: &'a str,
) -> impl DoubleEndedIterator<Item = &'a Entry> {
    b.iter().filter(move |x| x.parent() == id && x.kind == kind)
}
pub fn failed(b: &Book, r: &Entry) -> bool {
    !r.get("failure").is_empty()
        || children(b, r.id, "review").any(|x| !x.get("failure").is_empty())
}
pub fn release(b: &Book, id: usize) -> Option<&Entry> {
    b.iter()
        .rev()
        .find(|x| x.parent() == id && matches!(x.kind.as_str(), "publish" | "withdraw"))
        .filter(|x| x.kind == "publish")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_keeps_elapsed_minutes() {
        assert_eq!(clock(3601), "60:01");
    }
    #[test]
    fn quantities_are_whole() {
        for s in ["-1", "1.2", "1e6", "10000001", ""] {
            assert!(number(s).is_err());
        }
    }
    #[test]
    fn leap_days() {
        assert!(date("2024-02-29").is_ok());
        assert!(date("2026-02-29").is_err());
    }
    #[test]
    fn trace_preserves_missing_values() {
        let r = Entry {
            id: 1,
            kind: "roast".into(),
            fields: Fields::from([
                ("trace".into(), "0,21.25\n30,,P2, fan".into()),
                ("drop".into(), "45".into()),
            ]),
        };
        let rows = r.readings().unwrap();
        assert_eq!(rows[0].temp, Some(21.25));
        assert!(rows[1].temp.is_none());
        assert_eq!(rows[1].setting, "P2, fan");
    }
}
