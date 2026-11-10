mod cache;
mod watch;
use crate::{Error, Result, profiles::ProfileStore};
pub use cache::*;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
pub use watch::WatchRuntime;
#[derive(Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: i64,
    pub name: String,
    pub folder: PathBuf,
    pub profile: String,
    pub enabled: bool,
}
#[derive(Serialize)]
pub struct Activity {
    pub id: i64,
    pub rule_id: i64,
    pub path: String,
    pub message: String,
    pub job_id: Option<i64>,
    pub time: String,
}
pub struct AutomationStore {
    db: Mutex<Connection>,
    pub(crate) db_path: PathBuf,
}
impl AutomationStore {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode=WAL;CREATE TABLE IF NOT EXISTS hash_cache(path TEXT PRIMARY KEY,version TEXT NOT NULL,hash TEXT NOT NULL,used INTEGER NOT NULL);CREATE TABLE IF NOT EXISTS watch_status(rule_id INTEGER PRIMARY KEY,state TEXT NOT NULL,message TEXT NOT NULL);CREATE TABLE IF NOT EXISTS rules(id INTEGER PRIMARY KEY,json TEXT NOT NULL);CREATE TABLE IF NOT EXISTS activity(id INTEGER PRIMARY KEY,rule_id INTEGER NOT NULL,path TEXT NOT NULL,message TEXT NOT NULL,job_id INTEGER,time TEXT DEFAULT CURRENT_TIMESTAMP);")?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS rule_ids(id INTEGER PRIMARY KEY AUTOINCREMENT); INSERT OR IGNORE INTO rule_ids SELECT id FROM rules;")?;
        Ok(Self {
            db: Mutex::new(db),
            db_path: std::fs::canonicalize(path)?,
        })
    }
    fn db(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.db
            .lock()
            .map_err(|_| Error::Usage("Automation lock".into()))
    }
    pub fn list(&self) -> Result<Vec<Rule>> {
        let db = self.db()?;
        let mut s = db.prepare("SELECT id,json FROM rules ORDER BY id LIMIT 100")?;
        let mut rows = vec![];
        for r in s.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, json) = r?;
            let mut row: Rule =
                serde_json::from_str(&json).map_err(|e| Error::Input(e.to_string()))?;
            row.id = id;
            rows.push(row);
        }
        Ok(rows)
    }
    pub fn save(&self, rule: &Rule, profiles: &ProfileStore) -> Result<i64> {
        if rule.id < 0
            || rule.name.trim().is_empty()
            || rule.name.len() > 200
            || rule.profile.trim().is_empty()
            || rule.profile.len() > 200
            || !rule.folder.is_absolute()
            || rule.folder.as_os_str().len() > 4096
        {
            return Err(Error::Usage("Rule name/profile/absolute folder".into()));
        }
        // Disabling must remain possible when the watched folder or profile was removed.
        if rule.id > 0 && !rule.enabled {
            let changed = self.db()?.execute(
                "UPDATE rules SET json=?1 WHERE id=?2",
                params![
                    serde_json::to_string(rule).map_err(|e| Error::Input(e.to_string()))?,
                    rule.id
                ],
            )?;
            if changed == 0 {
                return Err(Error::Usage("Unknown automation rule".into()));
            }
            return Ok(rule.id);
        }

        if rule.name.trim().is_empty()
            || rule.name.len() > 200
            || !rule.folder.is_absolute()
            || !rule.folder.is_dir()
        {
            return Err(Error::Usage(
                "Rule needs name and existing absolute input folder".into(),
            ));
        }
        let profile = profiles.get(&rule.profile)?;
        profile.validate()?;
        let output = profile.output_dir.ok_or_else(|| {
            Error::Usage("Automation profile needs an explicit output folder".into())
        })?;
        std::fs::create_dir_all(&output)?;
        if std::fs::canonicalize(&rule.folder)?.starts_with(std::fs::canonicalize(&output)?) {
            return Err(Error::Usage(
                "Watched folder cannot be inside output folder".into(),
            ));
        }
        let mut db = self.db()?;
        if rule.id == 0 {
            let count: i64 = db.query_row("SELECT COUNT(*) FROM rules", [], |r| r.get(0))?;
            if count >= 100 {
                return Err(Error::Limit("100 automation rules".into()));
            }
            let tx = db.transaction()?;
            tx.execute("INSERT INTO rule_ids DEFAULT VALUES", [])?;
            let id = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO rules(id,json) VALUES(?1,?2)",
                params![
                    id,
                    serde_json::to_string(rule).map_err(|e| Error::Input(e.to_string()))?
                ],
            )?;
            tx.commit()?;
            Ok(id)
        } else {
            db.execute(
                "UPDATE rules SET json=?1 WHERE id=?2",
                params![
                    serde_json::to_string(rule).map_err(|e| Error::Input(e.to_string()))?,
                    rule.id
                ],
            )?;
            Ok(rule.id)
        }
    }
    pub fn delete(&self, id: i64) -> Result<()> {
        let db = self.db()?;
        db.execute("DELETE FROM rules WHERE id=?1", [id])?;
        db.execute("DELETE FROM watch_status WHERE rule_id=?1", [id])?;
        Ok(())
    }
    pub fn pause_all(&self) -> Result<()> {
        let db = self.db()?;
        db.execute(
            "UPDATE rules SET json=json_set(json,'$.enabled',json('false'))",
            [],
        )?;
        Ok(())
    }
    pub fn any_enabled(&self) -> Result<bool> {
        Ok(self.list()?.iter().any(|r| r.enabled))
    }
    pub fn log(&self, rule: i64, path: &Path, message: &str, job: Option<i64>) -> Result<()> {
        let db = self.db()?;
        db.execute(
            "INSERT INTO activity(rule_id,path,message,job_id) VALUES(?1,?2,?3,?4)",
            params![rule, path.to_string_lossy(), message, job],
        )?;
        db.execute(
            "DELETE FROM activity WHERE id <= (SELECT MAX(id)-10000 FROM activity)",
            [],
        )?;
        Ok(())
    }
    pub fn activity(&self, limit: u32) -> Result<Vec<Activity>> {
        if !(1..=500).contains(&limit) {
            return Err(Error::Usage("Activity limit 1–500".into()));
        }
        let db = self.db()?;
        let mut s = db.prepare(
            "SELECT id,rule_id,path,message,job_id,time FROM activity ORDER BY id DESC LIMIT ?1",
        )?;
        Ok(s.query_map([limit], |r| {
            Ok(Activity {
                id: r.get(0)?,
                rule_id: r.get(1)?,
                path: r.get(2)?,
                message: r.get(3)?,
                job_id: r.get(4)?,
                time: r.get(5)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?)
    }
}
