use super::*;
#[derive(Serialize)]
pub struct RecentJob {
    pub job: Job,
    pub source: Option<crate::Format>,
    pub finished_at: i64,
}
impl Queue {
    pub fn track_usage(&self, store: Arc<crate::profiles::ProfileStore>) -> Result<()> {
        store.prune_usage(store.preferences()?.retention)?;
        *lock(&self.usage_store)? = Some(store);
        Ok(())
    }
    pub fn last_finished(&self) -> Result<Option<RecentJob>> {
        let row=lock(&self.db)?.query_row("SELECT id,source_format,updated_at FROM jobs WHERE state IN ('done','failed') ORDER BY updated_at DESC,id DESC LIMIT 1",[],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,Option<String>>(1)?,r.get::<_,i64>(2)?))).optional()?;
        row.map(|(id, source, finished_at)| {
            Ok(RecentJob {
                job: self.get(id)?,
                source: source.as_deref().and_then(|s| crate::Format::parse(s).ok()),
                finished_at,
            })
        })
        .transpose()
    }
}
