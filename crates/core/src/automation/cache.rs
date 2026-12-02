use super::*;
use crate::FileVersion;
#[derive(Serialize)]
pub struct WatchStatus {
    pub rule_id: i64,
    pub state: String,
    pub message: String,
}
impl AutomationStore {
    pub fn status(&self, id: i64, state: &str, message: &str) -> Result<()> {
        self.db()?.execute("INSERT INTO watch_status(rule_id,state,message) VALUES(?1,?2,?3) ON CONFLICT(rule_id) DO UPDATE SET state=excluded.state,message=excluded.message WHERE watch_status.state<>excluded.state OR watch_status.message<>excluded.message",params![id,state,message])?;
        Ok(())
    }
    pub fn statuses(&self) -> Result<Vec<WatchStatus>> {
        let db = self.db()?;
        let mut s = db.prepare("SELECT rule_id,state,message FROM watch_status")?;
        Ok(s.query_map([], |r| {
            Ok(WatchStatus {
                rule_id: r.get(0)?,
                state: r.get(1)?,
                message: r.get(2)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?)
    }
    pub fn cached_hash(&self, path: &Path, version: &FileVersion) -> Result<Option<String>> {
        use rusqlite::OptionalExtension;
        let key = crate::file_version::path_key(path)?;
        let db = self.db()?;
        let hash: Option<String> = db
            .query_row(
                "SELECT hash FROM hash_cache WHERE path=?1 AND version=?2",
                params![key, version.key()],
                |r| r.get(0),
            )
            .optional()?;
        if hash.is_some() {
            // Pruning keeps the most recently used entries, so a hit refreshes it.
            db.execute(
                "UPDATE hash_cache SET used=unixepoch() WHERE path=?1",
                params![key],
            )?;
        }
        Ok(hash)
    }
    pub fn cache_hash(&self, path: &Path, version: &FileVersion, hash: &str) -> Result<()> {
        let db = self.db()?;
        db.execute("INSERT OR REPLACE INTO hash_cache(path,version,hash,used) VALUES(?1,?2,?3,unixepoch())",params![crate::file_version::path_key(path)?,version.key(),hash])?;
        Ok(())
    }
    pub fn prune_hash_cache(&self) -> Result<()> {
        self.db()?.execute("DELETE FROM hash_cache WHERE path IN (SELECT path FROM hash_cache ORDER BY used DESC LIMIT -1 OFFSET 100000)",[])?;
        Ok(())
    }
}
