use super::*;
#[derive(Serialize)]
pub struct UsageStat {
    pub source: Format,
    pub target: Format,
    pub count: u64,
    pub last_used: i64,
}
impl ProfileStore {
    pub fn record_usage(
        &self,
        key: &str,
        source: Format,
        target: Format,
        completed_at: i64,
    ) -> Result<()> {
        self.db()?.execute("INSERT OR IGNORE INTO conversion_usage(job_key,source,target,completed_at) VALUES(?1,?2,?3,?4)",params![key,source.extension(),target.extension(),completed_at])?;
        Ok(())
    }
    pub fn usage(&self) -> Result<Vec<UsageStat>> {
        let db = self.db()?;
        let mut s=db.prepare("SELECT source,target,COUNT(*),MAX(completed_at) FROM conversion_usage GROUP BY source,target ORDER BY source,target")?;
        let rows = s
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)? as u64,
                    r.get::<_, i64>(3)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(a, b, count, last_used)| {
                Ok(UsageStat {
                    source: Format::parse(&a)?,
                    target: Format::parse(&b)?,
                    count,
                    last_used,
                })
            })
            .collect()
    }
    pub fn clear_usage(&self) -> Result<()> {
        self.db()?.execute("DELETE FROM conversion_usage", [])?;
        Ok(())
    }
    pub fn prune_usage(&self, policy: crate::Retention) -> Result<()> {
        if !(1..=3650).contains(&policy.days) || !(1..=1000000).contains(&policy.max_terminal) {
            return Err(Error::Usage("Invalid preferences".into()));
        }
        let mut db = self.db()?;
        let tx = db.transaction()?;
        tx.execute(
            "DELETE FROM conversion_usage WHERE completed_at<unixepoch()-?1*86400",
            [policy.days],
        )?;
        tx.execute("DELETE FROM conversion_usage WHERE job_key IN (SELECT job_key FROM conversion_usage ORDER BY completed_at DESC,job_key DESC LIMIT -1 OFFSET ?1)",[policy.max_terminal])?;
        tx.commit()?;
        Ok(())
    }
}
