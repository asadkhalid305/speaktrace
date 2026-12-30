use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
pub struct HistoryEntry {
    id: i64,
    recorded_at: String,
    text: String,
    ended_at: Option<String>,
    session_id: Option<i64>,
    app_name: Option<String>,
    app_bundle_id: Option<String>,
}

fn initialize(connection: &Connection) -> Result<(), String> {
    let migrate = || -> rusqlite::Result<()> {
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version > 2 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if version == 0 {
            connection.execute_batch("CREATE TABLE entries (id INTEGER PRIMARY KEY, recorded_at TEXT NOT NULL, text TEXT NOT NULL);")?;
        }
        if version < 2 {
            connection.execute_batch("ALTER TABLE entries ADD COLUMN ended_at TEXT; ALTER TABLE entries ADD COLUMN session_id INTEGER; ALTER TABLE entries ADD COLUMN app_name TEXT; ALTER TABLE entries ADD COLUMN app_bundle_id TEXT; CREATE TABLE sessions (id INTEGER PRIMARY KEY, started_at TEXT NOT NULL); PRAGMA user_version = 2;")?;
        }
        Ok(())
    };
    connection.execute_batch("BEGIN IMMEDIATE").map_err(|error| error.to_string())?;
    match migrate() {
        Ok(()) => connection.execute_batch("COMMIT").map_err(|error| error.to_string()),
        Err(error) => {
            let _ = connection.execute_batch("ROLLBACK");
            if matches!(error, rusqlite::Error::InvalidQuery) {
                Err("This history was created by a newer version of SpeakTrace.".into())
            } else {
                Err(error.to_string())
            }
        }
    }
}

pub(crate) fn open(app: &tauri::AppHandle) -> Result<Connection, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    }
    let connection = Connection::open(dir.join("history.sqlite3")).map_err(|e| e.to_string())?;
    connection.pragma_update(None, "secure_delete", "ON").map_err(|e| e.to_string())?;
    initialize(&connection)?;
    Ok(connection)
}

fn insert(connection: &Connection, recorded_at: &str, text: &str) -> Result<i64, String> {
    if text.trim().is_empty() || recorded_at.trim().is_empty() { return Err("A timestamp and transcription are required.".into()); }
    connection.execute("INSERT INTO entries (recorded_at, text) VALUES (?1, ?2)", params![recorded_at, text]).map_err(|e| e.to_string())?;
    Ok(connection.last_insert_rowid())
}

pub(crate) struct CapturedSegment<'a> {
    pub start: &'a str,
    pub end: &'a str,
    pub text: &'a str,
    pub app_name: Option<&'a str>,
    pub app_bundle_id: Option<&'a str>,
}

pub(crate) fn insert_captured(connection: &mut Connection, segment: CapturedSegment<'_>, session: Option<i64>) -> Result<i64, String> {
    if segment.start.trim().is_empty() || segment.end.trim().is_empty() || segment.text.trim().is_empty() || segment.end < segment.start {
        return Err("A valid time range and transcription are required.".into());
    }
    let tx = connection.transaction().map_err(|e| e.to_string())?;
    let session_id = if let Some(id) = session {
        if !tx.query_row("SELECT EXISTS(SELECT 1 FROM sessions WHERE id = ?1)", [id], |r| r.get::<_, bool>(0)).map_err(|e| e.to_string())? {
            return Err("Session not found.".into());
        }
        id
    } else {
        tx.execute("INSERT INTO sessions (started_at) VALUES (?1)", [segment.start]).map_err(|e| e.to_string())?;
        tx.last_insert_rowid()
    };
    tx.execute("INSERT INTO entries (recorded_at, ended_at, text, session_id, app_name, app_bundle_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![segment.start, segment.end, segment.text, session_id, segment.app_name, segment.app_bundle_id]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(session_id)
}

fn list(connection: &Connection) -> Result<Vec<HistoryEntry>, String> {
    let mut statement = connection.prepare("SELECT id, recorded_at, text, ended_at, session_id, app_name, app_bundle_id FROM entries ORDER BY recorded_at DESC, id DESC").map_err(|e| e.to_string())?;
    let rows = statement.query_map([], |row| Ok(HistoryEntry { id: row.get(0)?, recorded_at: row.get(1)?, text: row.get(2)?, ended_at: row.get(3)?, session_id: row.get(4)?, app_name: row.get(5)?, app_bundle_id: row.get(6)? })).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_sample(app: tauri::AppHandle, recorded_at: String, text: String) -> Result<i64, String> {
    insert(&open(&app)?, &recorded_at, &text)
}

#[tauri::command]
pub fn list_history(app: tauri::AppHandle) -> Result<Vec<HistoryEntry>, String> {
    list(&open(&app)?)
}

#[tauri::command]
pub fn delete_history_entry(app: tauri::AppHandle, id: i64) -> Result<(), String> {
    delete(&open(&app)?, id)
}

fn delete(connection: &Connection, id: i64) -> Result<(), String> {
    let count = connection.execute("DELETE FROM entries WHERE id = ?1", [id]).map_err(|e| e.to_string())?;
    if count == 0 { return Err("That history entry no longer exists.".into()); }
    Ok(())
}

fn export_json(entries: &[HistoryEntry]) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(&serde_json::json!({"format": "speaktrace-history", "version": 1, "entries": entries})).map_err(|e| e.to_string())
}

fn write_export(path: &std::path::Path, database: &std::path::Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let same_path = path == database || match (std::fs::canonicalize(path), std::fs::canonicalize(database)) {
        (Ok(destination), Ok(source)) => destination == source,
        _ => false,
    };
    #[cfg(unix)]
    let same_inode = {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(path), std::fs::metadata(database)) {
            (Ok(destination), Ok(source)) => destination.dev() == source.dev() && destination.ino() == source.ino(),
            _ => false,
        }
    };
    #[cfg(not(unix))]
    let same_inode = false;
    if same_path || same_inode { return Err("Choose a different file from the history database.".into()); }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)] {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|e| format!("Could not write export: {e}"))?;
    file.write_all(data).map_err(|e| format!("Could not write export: {e}"))
}

#[tauri::command]
pub async fn export_history(app: tauri::AppHandle) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let entries = list(&open(&app)?)?;
        let selected = app.dialog().file().set_file_name("speaktrace-history.json")
            .add_filter("JSON", &["json"]).blocking_save_file();
        let Some(selected) = selected else { return Ok(false); };
        let path = selected.into_path().map_err(|e| e.to_string())?;
        let database = app.path().app_data_dir().map_err(|e| e.to_string())?.join("history.sqlite3");
        write_export(&path, &database, &export_json(&entries)?)?;
        Ok(true)
    }).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_persists_original_text_and_deletes_selected_entry() {
        let db = Connection::open_in_memory().unwrap();
        initialize(&db).unwrap();
        let first = insert(&db, "2026-01-01T10:00:00Z", "Um, I goed home.").unwrap();
        insert(&db, "2026-01-01T11:00:00Z", "Second sample").unwrap();
        let entries = list(&db).unwrap();
        assert_eq!(entries[0].text, "Second sample");
        assert_eq!(entries[1].text, "Um, I goed home.");
        delete(&db, first).unwrap();
        assert!(delete(&db, first).is_err());
        assert_eq!(list(&db).unwrap().len(), 1);
        assert!(insert(&db, "2026-01-01T10:00:00Z", "  ").is_err());
    }

    #[test]
    fn entries_survive_reopening_the_database() {
        let path = std::env::temp_dir().join(format!("speaktrace-history-test-{}.sqlite3", std::process::id()));
        {
            let db = Connection::open(&path).unwrap();
            initialize(&db).unwrap();
            insert(&db, "2026-01-01T10:00:00Z", "A saved sample").unwrap();
        }
        {
            let db = Connection::open(&path).unwrap();
            initialize(&db).unwrap();
            let entries = list(&db).unwrap();
            assert_eq!(entries[0].text, "A saved sample");
            delete(&db, entries[0].id).unwrap();
        }
        {
            let db = Connection::open(&path).unwrap();
            assert!(list(&db).unwrap().is_empty());
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn export_preserves_text_and_timestamp() {
        let entries = vec![HistoryEntry { id: 1, recorded_at: "2026-01-01T10:00:00Z".into(), text: "A \"quoted\" sample\nnext line".into(), ended_at: None, session_id: None, app_name: None, app_bundle_id: None }];
        let value: serde_json::Value = serde_json::from_slice(&export_json(&entries).unwrap()).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["entries"][0]["recorded_at"], entries[0].recorded_at);
        assert_eq!(value["entries"][0]["text"], entries[0].text);
    }

    #[test]
    fn export_creates_readable_private_json_file() {
        let destination = std::env::temp_dir().join(format!("speaktrace-export-test-{}.json", std::process::id()));
        let database = std::env::temp_dir().join(format!("speaktrace-export-db-test-{}.sqlite3", std::process::id()));
        let entries = vec![HistoryEntry { id: 8, recorded_at: "2026-01-01T10:00:00Z".into(), text: "Export test".into(), ended_at: None, session_id: None, app_name: None, app_bundle_id: None }];
        write_export(&destination, &database, &export_json(&entries).unwrap()).unwrap();
        let output: serde_json::Value = serde_json::from_slice(&std::fs::read(&destination).unwrap()).unwrap();
        assert_eq!(output["entries"][0]["text"], "Export test");
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&destination).unwrap().permissions().mode() & 0o077, 0);
        }
        std::fs::remove_file(destination).unwrap();
    }

    #[test]
    fn export_cannot_overwrite_database() {
        let path = std::env::temp_dir().join(format!("speaktrace-protected-test-{}.sqlite3", std::process::id()));
        std::fs::write(&path, b"database contents").unwrap();
        assert!(write_export(&path, &path, b"export").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"database contents");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn stores_segments_in_sessions_and_rejects_missing_session() {
        let mut db = Connection::open_in_memory().unwrap(); initialize(&db).unwrap();
        let segment = || CapturedSegment { start: "2026-01-01T10:00:00Z", end: "2026-01-01T10:00:04Z", text: "Speech", app_name: Some("Example"), app_bundle_id: Some("dev.example") };
        let session = insert_captured(&mut db, segment(), None).unwrap();
        insert_captured(&mut db, segment(), Some(session)).unwrap();
        assert!(insert_captured(&mut db, segment(), Some(999)).is_err());
        let entries = list(&db).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].session_id, Some(session));
        assert_eq!(entries[0].app_name.as_deref(), Some("Example"));
    }

    #[test]
    fn migrates_existing_manual_history_without_changing_text() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE entries (id INTEGER PRIMARY KEY, recorded_at TEXT NOT NULL, text TEXT NOT NULL); INSERT INTO entries VALUES (1, '2026-01-01T10:00:00Z', 'Original text'); PRAGMA user_version = 1;").unwrap();
        initialize(&db).unwrap();
        let entries = list(&db).unwrap();
        assert_eq!(entries[0].text, "Original text");
        assert!(entries[0].session_id.is_none());
        assert_eq!(db.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0)).unwrap(), 2);
    }

    #[test]
    fn rejects_newer_database_versions() {
        let db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "user_version", 3).unwrap();
        assert!(initialize(&db).is_err());
    }
}
