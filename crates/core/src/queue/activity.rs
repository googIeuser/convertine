use super::*;
#[derive(Default, Clone, Copy, serde::Serialize)]
pub struct QueueActivity {
    pub queued: u64,
    pub running: u64,
    pub progress: u8,
}
impl QueueActivity {
    pub fn pending(&self) -> u64 {
        self.queued + self.running
    }
}
#[derive(Default, serde::Serialize)]
pub struct CompletionSummary {
    pub done: u64,
    pub failed: u64,
    pub cancelled: u64,
    pub last_id: i64,
}
pub(super) fn allocate(tx: &rusqlite::Transaction<'_>) -> Result<i64> {
    tx.execute("UPDATE queue_sequence SET value=value+1 WHERE id=1", [])?;
    Ok(
        tx.query_row("SELECT value FROM queue_sequence WHERE id=1", [], |r| {
            r.get(0)
        })?,
    )
}
impl Queue {
    pub fn activity(&self) -> Result<QueueActivity> {
        Ok(lock(&self.db)?.query_row("SELECT COALESCE(SUM(state='queued'),0),COALESCE(SUM(state='running'),0),COALESCE(AVG(CASE WHEN state='running' THEN progress END),0) FROM jobs WHERE state IN ('queued','running')", [], |r| Ok(QueueActivity { queued:r.get::<_, i64>(0)? as u64,running:r.get::<_, i64>(1)? as u64,progress:r.get::<_, f64>(2)? as u8 }))?)
    }
    pub fn completions_after(&self, after: i64) -> Result<CompletionSummary> {
        Ok(lock(&self.db)?.query_row("SELECT COALESCE(SUM(state='done'),0),COALESCE(SUM(state='failed'),0),COALESCE(SUM(state='cancelled'),0),COALESCE(MAX(id),?1) FROM jobs WHERE id>?1 AND state IN ('done','failed','cancelled')", [after], |r| Ok(CompletionSummary {done:r.get::<_, i64>(0)? as u64,failed:r.get::<_, i64>(1)? as u64,cancelled:r.get::<_, i64>(2)? as u64,last_id:r.get(3)?}))?)
    }
    pub fn forget_automation_rule(&self, id: i64) -> Result<()> {
        if id <= 0 {
            return Err(Error::Usage("Invalid automation rule".into()));
        }
        lock(&self.db)?.execute(
            "DELETE FROM automation_keys WHERE key LIKE ?1",
            [format!("{id}:%")],
        )?;
        Ok(())
    }
}
