use crate::model::*;
use rusqlite::Connection;
pub fn open(path: &str) -> Result<Connection> {
    let db = Connection::open(path).map_err(err)?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")
        .map_err(err)?;
    match db
        .query_row("pragma user_version", [], |r| r.get::<_, i32>(0))
        .map_err(err)?
    {
        0 => db
            .execute_batch(include_str!("../migrations/001.sql"))
            .map_err(err)?,
        1 => (),
        2 => return Ok(db),
        _ => return Err("Unsupported database version".into()),
    }
    db.execute_batch(include_str!("../migrations/002.sql"))
        .map_err(err)?;
    Ok(db)
}
pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn read(db: &Connection) -> Result<Book> {
    let mut stmt = db
        .prepare("SELECT record FROM journal ORDER BY id")
        .map_err(err)?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
    rows.map(|r| serde_json::from_str(&r.map_err(err)?).map_err(err))
        .collect()
}
pub fn save(db: &mut Connection, kind: String, mut fields: Fields) -> Result<String> {
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    let book = read(&tx)?;
    let entries = if kind == "import" {
        check(book.is_empty(), "Restore requires an empty journal.")?;
        decode(fields.remove("data").unwrap_or_default().trim())?
    } else {
        vec![Entry {
            id: book.len() + 1,
            kind,
            fields,
        }]
    };
    let dest = append(&tx, book, entries)?;
    tx.commit().map_err(err)?;
    Ok(dest)
}
pub fn append(tx: &rusqlite::Transaction<'_>, mut book: Book, entries: Book) -> Result<String> {
    let mut dest = "/".to_string();
    for entry in entries {
        entry.validate(&book)?;
        dest = match entry.kind.as_str() {
            "lot" => "/inventory".into(),
            "roast" => format!("/e/{}", entry.id),
            _ => format!("/e/{}", entry.parent()),
        };
        tx.execute(
            "INSERT INTO journal VALUES (?,?)",
            rusqlite::params![entry.id as i64, serde_json::to_string(&entry).map_err(err)?],
        )
        .map_err(err)?;
        book.push(entry);
    }
    Ok(dest)
}
pub fn export(b: &Book, csv: bool) -> Result<String> {
    if !csv {
        return serde_json::to_string_pretty(b).map_err(err);
    }
    let mut w = csv::Writer::from_writer(vec![]);
    w.write_record(["id", "kind", "fields"]).map_err(err)?;
    for e in b {
        w.serialize((
            e.id,
            &e.kind,
            serde_json::to_string(&e.fields).map_err(err)?,
        ))
        .map_err(err)?;
    }
    String::from_utf8(w.into_inner().map_err(err)?).map_err(err)
}
fn decode(s: &str) -> Result<Book> {
    if s.starts_with('[') {
        return serde_json::from_str(s).map_err(err);
    }
    check(
        s.lines().next() == Some("id,kind,fields"),
        "Expected journal JSON or CSV.",
    )?;
    csv::Reader::from_reader(s.as_bytes())
        .deserialize()
        .map(|row| {
            let (id, kind, fields): (usize, String, String) = row.map_err(err)?;
            Ok(Entry {
                id,
                kind,
                fields: serde_json::from_str(&fields).map_err(err)?,
            })
        })
        .collect()
}
