use super::*;
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Retention {
    pub days: u32,
    pub max_terminal: u32,
}
impl Default for Retention {
    fn default() -> Self {
        Self {
            days: 90,
            max_terminal: 20000,
        }
    }
}
pub(super) fn migrate(db: &Connection) -> Result<()> {
    let foreign_keys: i64 = db.query_row(
        "SELECT COUNT(*) FROM pragma_foreign_key_list('automation_keys')",
        [],
        |r| r.get(0),
    )?;
    if foreign_keys > 0 {
        db.execute_batch("BEGIN IMMEDIATE;CREATE TABLE automation_keys_independent(key TEXT PRIMARY KEY,job_id INTEGER NOT NULL);INSERT INTO automation_keys_independent SELECT key,job_id FROM automation_keys;DROP TABLE automation_keys;ALTER TABLE automation_keys_independent RENAME TO automation_keys;COMMIT;")?;
    }
    for (table, column, definition) in [
        ("jobs", "source_format", "TEXT"),
        ("jobs", "created_at", "INTEGER NOT NULL DEFAULT 0"),
        ("jobs", "updated_at", "INTEGER NOT NULL DEFAULT 0"),
        ("job_outputs", "stamp", "TEXT"),
        ("job_outputs", "job_id", "INTEGER"),
        ("items", "source_key", "TEXT"),
    ] {
        let mut s = db.prepare(&format!("PRAGMA table_info({table})"))?;
        let columns = s
            .query_map([], |r| r.get::<_, String>(1))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if !columns.iter().any(|c| c == column) {
            db.execute(
                &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
                [],
            )?;
        }
    }
    db.execute(
        "UPDATE jobs SET created_at=unixepoch() WHERE created_at=0",
        [],
    )?;
    // Preserve real historical timestamps, including old terminal records.
    db.execute(
        "UPDATE jobs SET updated_at=created_at WHERE updated_at=0",
        [],
    )?;
    db.execute("DELETE FROM job_outputs WHERE stamp IS NULL", [])?;
    db.execute_batch("CREATE INDEX IF NOT EXISTS jobs_retention ON jobs(state,updated_at,id);CREATE INDEX IF NOT EXISTS items_source_key ON items(source_key);CREATE TABLE IF NOT EXISTS recovery_dirs(path TEXT PRIMARY KEY);")?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS queue_sequence(id INTEGER PRIMARY KEY CHECK(id=1),value INTEGER NOT NULL);INSERT OR IGNORE INTO queue_sequence VALUES(1,0);UPDATE queue_sequence SET value=MAX(value,COALESCE((SELECT MAX(id) FROM jobs),0),COALESCE((SELECT MAX(job_id) FROM automation_keys),0),COALESCE((SELECT MAX(job_id) FROM job_outputs),0)) WHERE id=1;")?;
    Ok(())
}
impl Queue {
    pub fn prune(&self, policy: Retention) -> Result<usize> {
        let count = {
            let mut db = lock(&self.db)?;
            prune(&mut db, policy)?
        };
        if let Some(store) = lock(&self.usage_store)?.clone() {
            store.prune_usage(policy)?;
        }
        Ok(count)
    }
}
pub(super) fn prune(db: &mut Connection, p: Retention) -> Result<usize> {
    if !(1..=3650).contains(&p.days) || !(1..=1000000).contains(&p.max_terminal) {
        return Err(Error::Usage("Retention days 1–3650, rows 1–1000000".into()));
    }
    let tx = db.transaction()?;
    tx.execute_batch("CREATE TEMP TABLE IF NOT EXISTS prune_jobs(id INTEGER PRIMARY KEY);DELETE FROM prune_jobs;")?;
    tx.execute("INSERT INTO prune_jobs SELECT id FROM jobs WHERE state IN ('done','failed','cancelled') AND updated_at<unixepoch()-?1*86400",[p.days])?;
    tx.execute("INSERT OR IGNORE INTO prune_jobs SELECT id FROM jobs WHERE state IN ('done','failed','cancelled') ORDER BY id DESC LIMIT -1 OFFSET ?1",[p.max_terminal])?;
    tx.execute(
        "DELETE FROM items WHERE job_id IN (SELECT id FROM prune_jobs)",
        [],
    )?;
    let n = tx.execute(
        "DELETE FROM jobs WHERE id IN (SELECT id FROM prune_jobs)",
        [],
    )?;
    tx.execute("DELETE FROM prune_jobs", [])?;
    tx.commit()?;
    Ok(n)
}
