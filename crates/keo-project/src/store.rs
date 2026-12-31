//! Local database: recent projects, recovery copies, versions, settings, AI history. It never holds API keys.
use keo_core::{data_dir, new_id, now_ms, KeoError, Result};
use keo_timeline::Project;
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::sync::OnceLock;

fn db(e: rusqlite::Error) -> KeoError { KeoError::Io(std::io::Error::other(format!("Local database: {e}"))) }
#[derive(Debug, Clone, Serialize)]
pub struct Recent { pub id: String, pub name: String, pub path: String, pub opened: i64, pub width: u32, pub height: u32, pub seconds: f64, pub thumb: Option<String>, pub exists: bool }
#[derive(Debug, Clone, Serialize)]
pub struct Saved { pub id: String, pub project_id: String, pub name: String, pub at: i64, pub path: String }
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiRecord { pub id: String, pub project_id: String, pub at: i64, pub mode: String, pub prompt: String, pub provider: String, pub model: String, pub status: String, pub summary: String, pub changes: Vec<String>, pub sent: String, pub input_tokens: u64, pub output_tokens: u64, pub cost: Option<f64>, pub error: String }
pub struct Store { c: Mutex<Connection> }
/// The shared database. If the file cannot be opened the app still runs with a temporary one.
pub fn store() -> &'static Store {
    static S: OnceLock<Store> = OnceLock::new();
    S.get_or_init(|| { let _ = std::fs::create_dir_all(data_dir()); Store::open(&data_dir().join("keo.db")).unwrap_or_else(|e| { eprintln!("{e}"); Store::memory() }) })
}
impl Store {
    pub fn open(p: &Path) -> Result<Self> { Self::init(Connection::open(p).map_err(db)?) }
    fn memory() -> Self { Self::init(Connection::open_in_memory().unwrap()).unwrap() }
    fn init(c: Connection) -> Result<Self> {
        c.busy_timeout(std::time::Duration::from_secs(5)).map_err(db)?;
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
            CREATE TABLE IF NOT EXISTS recents(id TEXT PRIMARY KEY, name TEXT, path TEXT, opened INT, width INT, height INT, seconds REAL, thumb TEXT);
            CREATE TABLE IF NOT EXISTS autosaves(id TEXT PRIMARY KEY, project_id TEXT, name TEXT, at INT, path TEXT, data BLOB, open INT);
            CREATE INDEX IF NOT EXISTS autosave_project ON autosaves(project_id, at);
            CREATE TABLE IF NOT EXISTS versions(id TEXT PRIMARY KEY, project_id TEXT, name TEXT, at INT, data BLOB);
            CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT);
            CREATE TABLE IF NOT EXISTS ai(id TEXT PRIMARY KEY, project_id TEXT, at INT, data TEXT);
            CREATE INDEX IF NOT EXISTS ai_at ON ai(at);
            CREATE TABLE IF NOT EXISTS media(project_id TEXT, id TEXT, name TEXT, path TEXT, kind TEXT, size INT, key TEXT, seen INT, PRIMARY KEY(project_id, id));
            CREATE INDEX IF NOT EXISTS media_file ON media(size, path);
            CREATE TABLE IF NOT EXISTS media_facts(key TEXT, kind TEXT, model TEXT, created_at INT, data TEXT, PRIMARY KEY(key, kind));").map_err(db)?;
        Ok(Self { c: Mutex::new(c) })
    }
    pub fn get(&self, k: &str) -> Value { self.c.lock().query_row("SELECT value FROM settings WHERE key=?1", [k], |r| r.get::<_, String>(0)).optional().ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null) }
    pub fn set(&self, k: &str, v: &Value) -> Result<()> { self.c.lock().execute("INSERT INTO settings VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", params![k, v.to_string()]).map_err(db)?; Ok(()) }

    pub fn opened(&self, p: &Project, path: &Path, thumb: Option<&Path>) -> Result<()> {
        let s = p.seq();
        self.c.lock().execute("INSERT INTO recents VALUES(?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(id) DO UPDATE SET name=?2,path=?3,opened=?4,width=?5,height=?6,seconds=?7,thumb=COALESCE(?8,thumb)", params![p.id, p.name, path.to_string_lossy(), now_ms(), p.settings.width, p.settings.height, p.settings.fps.secs(s.duration() as f64), thumb.map(|t| t.to_string_lossy().into_owned())]).map_err(db)?;
        Ok(())
    }
    pub fn recents(&self) -> Result<Vec<Recent>> {
        let c = self.c.lock();
        let mut q = c.prepare("SELECT id,name,path,opened,width,height,seconds,thumb FROM recents ORDER BY opened DESC LIMIT 60").map_err(db)?;
        let r = q.query_map([], |r| { let path: String = r.get(2)?; Ok(Recent { id: r.get(0)?, name: r.get(1)?, exists: Path::new(&path).exists(), path, opened: r.get(3)?, width: r.get(4)?, height: r.get(5)?, seconds: r.get(6)?, thumb: r.get(7)? }) }).map_err(db)?;
        r.collect::<rusqlite::Result<_>>().map_err(db)
    }
    /// Remove from the list only; the project file is kept.
    pub fn forget(&self, id: &str) -> Result<()> { self.c.lock().execute("DELETE FROM recents WHERE id=?1", [id]).map_err(db)?; Ok(()) }

    /// Keep a recovery copy. The newest 20 per project are kept.
    pub fn autosave(&self, p: &Project, path: &Path) -> Result<()> {
        let data = serde_json::to_vec(p)?;
        let mut c = self.c.lock();
        let t = c.transaction().map_err(db)?;
        t.execute("UPDATE autosaves SET open=0 WHERE project_id=?1", [&p.id]).map_err(db)?;
        t.execute("INSERT INTO autosaves VALUES(?1,?2,?3,?4,?5,?6,1)", params![new_id("sav"), p.id, p.name, now_ms(), path.to_string_lossy(), data]).map_err(db)?;
        t.execute("DELETE FROM autosaves WHERE project_id=?1 AND id NOT IN (SELECT id FROM autosaves WHERE project_id=?1 ORDER BY at DESC, rowid DESC LIMIT 20)", [&p.id]).map_err(db)?;
        t.commit().map_err(db)
    }
    /// The project was saved or its changes were discarded, so there is nothing to recover.
    pub fn settled(&self, project: &str) -> Result<()> { self.c.lock().execute("UPDATE autosaves SET open=0 WHERE project_id=?1", [project]).map_err(db)?; Ok(()) }
    fn saved(&self, sql: &str, p: &[&dyn rusqlite::ToSql]) -> Result<Vec<Saved>> {
        let c = self.c.lock();
        let mut q = c.prepare(sql).map_err(db)?;
        let r = q.query_map(p, |r| Ok(Saved { id: r.get(0)?, project_id: r.get(1)?, name: r.get(2)?, at: r.get(3)?, path: r.get(4)? })).map_err(db)?;
        r.collect::<rusqlite::Result<_>>().map_err(db)
    }
    /// Unsaved work left by a crash.
    pub fn recoverable(&self) -> Result<Vec<Saved>> { self.saved("SELECT id,project_id,name,at,path FROM autosaves WHERE open=1 ORDER BY at DESC", &[]) }
    pub fn autosaves(&self, project: &str) -> Result<Vec<Saved>> { self.saved("SELECT id,project_id,name,at,path FROM autosaves WHERE project_id=?1 ORDER BY at DESC", &[&project]) }
    pub fn versions(&self, project: &str) -> Result<Vec<Saved>> { self.saved("SELECT id,project_id,name,at,'' FROM versions WHERE project_id=?1 ORDER BY at DESC, rowid DESC", &[&project]) }
    pub fn add_version(&self, p: &Project, name: &str) -> Result<String> { let id = new_id("ver"); self.c.lock().execute("INSERT INTO versions VALUES(?1,?2,?3,?4,?5)", params![id, p.id, name, now_ms(), serde_json::to_vec(p)?]).map_err(db)?; Ok(id) }
    /// A version that came with a project file, under its own id and time. One that is already here stays as it is.
    pub fn keep_version(&self, id: &str, p: &Project, name: &str, at: i64) -> Result<()> { self.c.lock().execute("INSERT OR IGNORE INTO versions VALUES(?1,?2,?3,?4,?5)", params![id, p.id, name, at, serde_json::to_vec(p)?]).map_err(db)?; Ok(()) }
    pub fn delete_version(&self, id: &str) -> Result<()> { self.c.lock().execute("DELETE FROM versions WHERE id=?1", [id]).map_err(db)?; Ok(()) }
    /// Read a version or recovery copy, with the file it belongs to.
    pub fn snapshot(&self, id: &str) -> Result<(Project, String)> {
        let r: Option<(Vec<u8>, String)> = self.c.lock().query_row("SELECT data,'' FROM versions WHERE id=?1 UNION ALL SELECT data,path FROM autosaves WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(db)?;
        let (d, p) = r.ok_or_else(|| KeoError::NotFound("version".into()))?;
        Ok((crate::parse(&d)?, p))
    }
    pub fn ai_add(&self, r: &AiRecord) -> Result<()> { self.c.lock().execute("INSERT INTO ai VALUES(?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET data=?4", params![r.id, r.project_id, r.at, serde_json::to_string(r)?]).map_err(db)?; Ok(()) }
    pub fn ai_list(&self, project: Option<&str>, limit: usize) -> Result<Vec<AiRecord>> {
        let c = self.c.lock();
        let mut q = c.prepare("SELECT data FROM ai WHERE (?1 IS NULL OR project_id=?1) ORDER BY at DESC, rowid DESC LIMIT ?2").map_err(db)?;
        let r = q.query_map(params![project, limit as i64], |r| r.get::<_, String>(0)).map_err(db)?;
        Ok(r.flatten().filter_map(|s| serde_json::from_str(&s).ok()).collect())
    }
    pub fn ai_clear(&self) -> Result<()> { self.c.lock().execute("DELETE FROM ai", []).map_err(db)?; Ok(()) }

    /// Keep the media catalogue in step with a project. `key` names the file's contents; the last known one is kept while a file is missing.
    pub fn catalogue(&self, p: &Project, key: &dyn Fn(&keo_timeline::MediaAsset) -> Option<String>) -> Result<()> {
        let rows: Vec<_> = p.media.iter().map(|m| (m, key(m))).collect();
        let mut c = self.c.lock();
        let t = c.transaction().map_err(db)?;
        let ids = serde_json::to_string(&p.media.iter().map(|m| &m.id).collect::<Vec<_>>())?;
        t.execute("DELETE FROM media WHERE project_id=?1 AND id NOT IN (SELECT value FROM json_each(?2))", params![p.id, ids]).map_err(db)?;
        {
            let mut q = t.prepare("INSERT INTO media VALUES(?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(project_id,id) DO UPDATE SET name=?3,path=?4,kind=?5,size=?6,key=COALESCE(?7,CASE WHEN path=?4 THEN key END),seen=CASE WHEN ?7 IS NULL THEN seen ELSE ?8 END").map_err(db)?;
            for (m, k) in rows { q.execute(params![p.id, m.id, m.name, m.path, serde_json::to_value(m.kind)?.as_str(), m.size as i64, k, now_ms()]).map_err(db)?; }
        }
        t.commit().map_err(db)
    }
    /// Last known content key per media id.
    pub fn keys(&self, project: &str) -> Result<std::collections::HashMap<String, String>> {
        let c = self.c.lock();
        let mut q = c.prepare("SELECT id,key FROM media WHERE project_id=?1 AND key IS NOT NULL").map_err(db)?;
        let r = q.query_map([project], |r| Ok((r.get(0)?, r.get(1)?))).map_err(db)?;
        r.collect::<rusqlite::Result<_>>().map_err(db)
    }
    /// Other places where a file of this size has been used, in any project.
    pub fn places(&self, size: u64) -> Result<Vec<String>> {
        let c = self.c.lock();
        let mut q = c.prepare("SELECT DISTINCT path FROM media WHERE size=?1 LIMIT 200").map_err(db)?;
        let r = q.query_map([size as i64], |r| r.get(0)).map_err(db)?;
        r.collect::<rusqlite::Result<_>>().map_err(db)
    }
    /// Something measured about a file's contents, if the same model version measured it.
    pub fn fact<T: serde::de::DeserializeOwned>(&self, key: &str, kind: &str, model: &str) -> Option<T> {
        self.c.lock().query_row("SELECT data FROM media_facts WHERE key=?1 AND kind=?2 AND model=?3", [key, kind, model], |r| r.get::<_, String>(0)).optional().ok().flatten().and_then(|s| serde_json::from_str(&s).ok())
    }
    pub fn set_fact<T: Serialize>(&self, key: &str, kind: &str, model: &str, v: &T) -> Result<()> {
        self.c.lock().execute("INSERT INTO media_facts VALUES(?1,?2,?3,?4,?5) ON CONFLICT(key,kind) DO UPDATE SET model=?3,created_at=?4,data=?5", params![key, kind, model, now_ms(), serde_json::to_string(v)?]).map_err(db)?;
        Ok(())
    }
    /// (kind, model, time) of everything known about a file.
    pub fn facts(&self, key: &str) -> Result<Vec<(String, String, i64)>> {
        let c = self.c.lock();
        let mut q = c.prepare("SELECT kind,model,created_at FROM media_facts WHERE key=?1 ORDER BY kind").map_err(db)?;
        let r = q.query_map([key], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(db)?;
        r.collect::<rusqlite::Result<_>>().map_err(db)
    }
    /// Everything known about a file with its contents: kind, model and data.
    pub fn facts_of(&self, key: &str) -> Result<Vec<(String, String, Value)>> {
        let c = self.c.lock();
        let mut q = c.prepare("SELECT kind,model,data FROM media_facts WHERE key=?1 ORDER BY kind").map_err(db)?;
        let r = q.query_map([key], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?))).map_err(db)?;
        Ok(r.flatten().filter_map(|(k, m, d)| Some((k, m, serde_json::from_str(&d).ok()?))).collect())
    }
    /// Forget measurements of a file; an empty list forgets all of them.
    pub fn forget_facts(&self, key: &str, kinds: &[&str]) -> Result<()> {
        let c = self.c.lock();
        if kinds.is_empty() { c.execute("DELETE FROM media_facts WHERE key=?1", [key]).map_err(db)?; }
        for k in kinds { c.execute("DELETE FROM media_facts WHERE key=?1 AND kind=?2", [key, k]).map_err(db)?; }
        Ok(())
    }
    /// The same contents are now known under another key, for example after the file moved.
    pub fn copy_facts(&self, from: &str, to: &str) -> Result<()> {
        if from != to { self.c.lock().execute("INSERT OR IGNORE INTO media_facts SELECT ?2,kind,model,created_at,data FROM media_facts WHERE key=?1", [from, to]).map_err(db)?; }
        Ok(())
    }
}
