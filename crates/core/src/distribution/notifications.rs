use crate::{CompletionSummary, Queue, Result};
/// One completion notification per drained submission burst, with real SQL counts.
pub struct CompletionBatch {
    after: i64,
}
impl CompletionBatch {
    pub fn new(after: i64) -> Self {
        Self { after }
    }
    pub fn take(&mut self, queue: &Queue) -> Result<Option<CompletionSummary>> {
        if queue.activity()?.pending() > 0 {
            return Ok(None);
        }
        let result = queue.completions_after(self.after)?;
        if result.last_id == self.after {
            return Ok(None);
        }
        self.after = result.last_id;
        Ok(Some(result))
    }
}
