//! Full database backup and restore to gzipped JSON files, independent of pg_dump.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use laravel::db::{self, AssertSqlSafe};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::config::pos::Pos;
use crate::support::clock::StoreClock;

/// System tables that are left out of backups.
pub const EXCLUDED_TABLES: [&str; 8] = [
    "migrations",
    "cache",
    "cache_locks",
    "jobs",
    "job_batches",
    "failed_jobs",
    "sessions",
    "password_reset_tokens",
];

/// One backup file on disk.
#[derive(Clone, Debug)]
pub struct BackupFile {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
}

impl BackupFile {
    /// Display timestamp parsed from `backup-YYYYMMDD-HHMMSS.json.gz`.
    pub fn created_at_label(&self) -> String {
        let stamp = self.name.strip_prefix("backup-").unwrap_or(&self.name);

        if stamp.len() >= 15 {
            format!(
                "{}/{}/{} {}:{}",
                &stamp[6..8],
                &stamp[4..6],
                &stamp[0..4],
                &stamp[9..11],
                &stamp[11..13],
            )
        } else {
            String::new()
        }
    }
}

pub fn directory() -> PathBuf {
    let configured = laravel::config().section::<Pos>().backup_path.clone();

    match configured.as_deref().map(str::trim).filter(|path| !path.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => laravel::config().app.storage_path("app/backups"),
    }
}

pub fn keep() -> usize {
    laravel::config().section::<Pos>().backup_keep.max(1) as usize
}

pub fn time() -> String {
    laravel::config().section::<Pos>().backup_time.clone()
}

fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn sql_literal(value: &Value) -> String {
    match value {
        Value::Null => "NULL".to_owned(),
        Value::Bool(value) => if *value { "TRUE" } else { "FALSE" }.to_owned(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => format!("'{}'", text.replace('\'', "''")),
        other => format!("'{}'", other.to_string().replace('\'', "''")),
    }
}

async fn all_tables() -> laravel::Result<Vec<String>> {
    let connection = db::default_connection()?;
    let rows = connection
        .query(AssertSqlSafe(
            "SELECT table_name FROM information_schema.tables \
             WHERE table_schema = current_schema() AND table_type = 'BASE TABLE' ORDER BY table_name",
        ))
        .select()
        .await?;

    let mut tables = Vec::new();

    for row in rows {
        let name: String = row.try_get("table_name")?;

        if !EXCLUDED_TABLES.contains(&name.as_str()) {
            tables.push(name);
        }
    }

    Ok(tables)
}

async fn columns(table: &str) -> laravel::Result<Vec<String>> {
    let rows = db::query!(
        "SELECT column_name FROM information_schema.columns \
         WHERE table_schema = current_schema() AND table_name = {table} ORDER BY ordinal_position"
    )
    .select()
    .await?;

    let mut columns = Vec::new();

    for row in rows {
        columns.push(row.try_get::<String>("column_name")?);
    }

    Ok(columns)
}

/// Application tables ordered from parent to child, following foreign keys.
pub async fn tables() -> laravel::Result<Vec<String>> {
    let mut tables = all_tables().await?;
    let rows = db::query!(
        "SELECT kcu.table_name AS table_name, ccu.table_name AS foreign_table \
         FROM information_schema.table_constraints tc \
         JOIN information_schema.key_column_usage kcu \
           ON tc.constraint_name = kcu.constraint_name AND tc.table_schema = kcu.table_schema \
         JOIN information_schema.constraint_column_usage ccu \
           ON ccu.constraint_name = tc.constraint_name AND ccu.table_schema = tc.table_schema \
         WHERE tc.constraint_type = 'FOREIGN KEY' AND tc.table_schema = current_schema()"
    )
    .select()
    .await?;

    let known: HashSet<String> = tables.iter().cloned().collect();
    let mut dependencies: HashMap<String, Vec<String>> = HashMap::new();

    for row in rows {
        let table: String = row.try_get("table_name")?;
        let foreign: String = row.try_get("foreign_table")?;

        if foreign != table && known.contains(&foreign) {
            let entry = dependencies.entry(table).or_default();

            if !entry.contains(&foreign) {
                entry.push(foreign);
            }
        }
    }

    tables.sort();

    let mut sorted: Vec<String> = Vec::new();
    let mut visiting: HashSet<String> = HashSet::new();

    fn visit(
        table: &str,
        dependencies: &HashMap<String, Vec<String>>,
        sorted: &mut Vec<String>,
        visiting: &mut HashSet<String>,
    ) {
        if sorted.iter().any(|done| done == table) || visiting.contains(table) {
            return;
        }

        visiting.insert(table.to_owned());

        if let Some(parents) = dependencies.get(table) {
            for parent in parents {
                visit(parent, dependencies, sorted, visiting);
            }
        }

        sorted.push(table.to_owned());
    }

    for table in &tables {
        visit(table, &dependencies, &mut sorted, &mut visiting);
    }

    Ok(sorted)
}

/// Writes a new backup file and returns its full path.
pub async fn create() -> laravel::Result<String> {
    let dir = directory();

    fs::create_dir_all(&dir)
        .map_err(|error| laravel::Error::msg(format!("Tidak bisa membuat folder backup: {error}")))?;

    let moment = StoreClock::load().await?.now();
    let mut candidate = moment.clone();
    let mut path = dir.join(format!("backup-{}.json.gz", candidate.format("%Y%m%d-%H%M%S")));

    while path.exists() {
        candidate = candidate.plus(1.seconds());
        path = dir.join(format!("backup-{}.json.gz", candidate.format("%Y%m%d-%H%M%S")));
    }

    let mut tables_value = Map::new();
    let connection = db::default_connection()?;

    for table in tables().await? {
        let table_columns = columns(&table).await?;
        let ident = quote_ident(&table);
        let sql = if table_columns.iter().any(|column| column == "id") {
            format!("SELECT row_to_json(t) AS row FROM (SELECT * FROM {ident} ORDER BY id) t")
        } else {
            format!("SELECT row_to_json(t) AS row FROM (SELECT * FROM {ident}) t")
        };

        let rows = connection.query(AssertSqlSafe(sql)).select().await?;
        let mut values: Vec<Value> = Vec::with_capacity(rows.len());

        for row in rows {
            let value: Value = row.try_get("row")?;
            values.push(value);
        }

        tables_value.insert(table, Value::Array(values));
    }

    let migration: Option<String> = db::query!("SELECT MAX(migration) AS migration FROM migrations")
        .scalar::<String>()
        .await?;

    let meta = json!({
        "app": laravel::config().app.name,
        "driver": std::env::var("DB_CONNECTION").unwrap_or_else(|_| "postgres".to_owned()),
        "created_at": moment.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        "migration": migration,
    });

    let payload = json!({ "meta": meta, "tables": Value::Object(tables_value) });
    let encoded = serde_json::to_vec(&payload).map_err(|error| laravel::Error::msg(error.to_string()))?;
    let file = fs::File::create(&path)
        .map_err(|error| laravel::Error::msg(format!("Tidak bisa menulis file backup: {error}")))?;
    let mut encoder = GzEncoder::new(file, Compression::new(6));
    encoder
        .write_all(&encoded)
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    encoder
        .finish()
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(path.to_string_lossy().to_string())
}

/// Restores a backup file, replacing the rows of every table it contains.
pub async fn restore(path: &Path) -> laravel::Result<HashMap<String, usize>> {
    let bytes =
        fs::read(path).map_err(|error| laravel::Error::msg(format!("File backup tidak dapat dibaca: {error}")))?;
    let mut decoder = GzDecoder::new(&bytes[..]);
    let mut text = String::new();
    decoder
        .read_to_string(&mut text)
        .map_err(|_| laravel::Error::msg("File backup tidak valid atau rusak."))?;
    let payload: Value =
        serde_json::from_str(&text).map_err(|_| laravel::Error::msg("File backup tidak valid atau rusak."))?;

    let Some(restored_tables) = payload.get("tables").and_then(Value::as_object) else {
        return Err(laravel::Error::msg("File backup tidak valid atau rusak."));
    };

    let ordered: Vec<String> = tables()
        .await?
        .into_iter()
        .filter(|table| restored_tables.contains_key(table))
        .collect();

    let mut counts: HashMap<String, usize> = HashMap::new();
    let connection = db::default_connection()?;

    db::transaction(async |_| {
        for table in ordered.iter().rev() {
            let sql = format!("DELETE FROM {}", quote_ident(table));
            connection.query(AssertSqlSafe(sql)).statement().await?;
        }

        for table in &ordered {
            let rows = restored_tables
                .get(table)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let table_columns = columns(table).await?;
            let ident = quote_ident(table);

            for chunk in rows.chunks(200) {
                let mut tuples: Vec<String> = Vec::with_capacity(chunk.len());
                let mut used_columns: Vec<String> = Vec::new();

                for row in chunk {
                    let Some(object) = row.as_object() else {
                        continue;
                    };

                    if used_columns.is_empty() {
                        used_columns = table_columns
                            .iter()
                            .filter(|column| object.contains_key(column.as_str()))
                            .cloned()
                            .collect();
                    }

                    let values: Vec<String> = used_columns
                        .iter()
                        .map(|column| sql_literal(object.get(column).unwrap_or(&Value::Null)))
                        .collect();
                    tuples.push(format!("({})", values.join(", ")));
                }

                if tuples.is_empty() {
                    continue;
                }

                let columns_sql: Vec<String> = used_columns.iter().map(|column| quote_ident(column)).collect();
                let sql = format!(
                    "INSERT INTO {ident} ({}) VALUES {}",
                    columns_sql.join(", "),
                    tuples.join(", ")
                );
                connection.query(AssertSqlSafe(sql)).statement().await?;
            }

            counts.insert(table.clone(), rows.len());
        }

        Ok(())
    })
    .await?;

    for table in &ordered {
        let table_columns = columns(table).await?;

        if table_columns.iter().any(|column| column == "id") {
            let ident = quote_ident(table);
            let name_literal = sql_literal(&Value::String(table.clone()));
            let sql = format!(
                "SELECT setval(pg_get_serial_sequence({name_literal}, 'id'), \
                 COALESCE((SELECT MAX(id) FROM {ident}), 1), \
                 (SELECT MAX(id) IS NOT NULL FROM {ident}))"
            );
            let _ = connection.query(AssertSqlSafe(sql)).statement().await;
        }
    }

    Ok(counts)
}

/// Backup files on disk, newest first.
pub fn list() -> Vec<BackupFile> {
    let dir = directory();
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut files: Vec<BackupFile> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();

            if !name.ends_with(".json.gz") {
                return None;
            }

            let size = entry.metadata().ok()?.len();

            Some(BackupFile {
                name,
                path: entry.path(),
                size,
            })
        })
        .collect();

    files.sort_by(|a, b| b.name.cmp(&a.name));
    files
}

/// Deletes older backups, keeping the newest `keep` files. Returns how many were removed.
pub fn prune(keep: usize) -> usize {
    let files = list();
    let mut removed = 0;

    for file in files.into_iter().skip(keep.max(1)) {
        if fs::remove_file(&file.path).is_ok() {
            removed += 1;
        }
    }

    removed
}

/// Finds a backup file by name, rejecting unsafe names.
pub fn find(name: &str) -> Option<PathBuf> {
    let stamp = name.strip_prefix("backup-")?.strip_suffix(".json.gz")?;

    if stamp.len() != 15 {
        return None;
    }

    let bytes = stamp.as_bytes();

    for (index, byte) in bytes.iter().enumerate() {
        let expected_dash = index == 8;

        if expected_dash {
            if *byte != b'-' {
                return None;
            }
        } else if !byte.is_ascii_digit() {
            return None;
        }
    }

    let path = directory().join(name);

    path.is_file().then_some(path)
}
