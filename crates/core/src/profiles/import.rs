use super::*;
use std::collections::BTreeSet;
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportPolicy {
    Reject,
    Rename,
    ReplaceConfirmed,
}
#[derive(Serialize)]
pub struct ImportEntry {
    pub profile: Profile,
    pub collision: bool,
    pub unc: bool,
    pub overwrite: bool,
}
#[derive(Serialize)]
pub struct ImportPreview {
    pub entries: Vec<ImportEntry>,
}
impl ProfileStore {
    pub fn preview_import(&self, json: &str) -> Result<ImportPreview> {
        let rows = parse(json)?;
        let mut existing = self
            .list()?
            .into_iter()
            .map(|p| p.name.to_lowercase())
            .collect::<BTreeSet<_>>();
        let entries = rows
            .into_iter()
            .map(|profile| {
                let collision = !existing.insert(profile.name.to_lowercase());
                let unc = profile
                    .output_dir
                    .as_ref()
                    .is_some_and(|p| p.to_string_lossy().starts_with(r"\\"));
                let overwrite = profile.conflict == Conflict::Overwrite;
                ImportEntry {
                    profile,
                    collision,
                    unc,
                    overwrite,
                }
            })
            .collect();
        Ok(ImportPreview { entries })
    }
    pub fn import_with_policy(
        &self,
        json: &str,
        policy: ImportPolicy,
        confirmed: bool,
    ) -> Result<usize> {
        let preview = self.preview_import(json)?;
        if !confirmed
            && preview.entries.iter().any(|e| {
                e.unc
                    || e.overwrite
                    || e.collision && matches!(policy, ImportPolicy::ReplaceConfirmed)
            })
        {
            return Err(Error::Usage(
                "Import needs explicit confirmation of replacement/network/overwrite settings"
                    .into(),
            ));
        }
        let mut db = self.db()?;
        let tx = db.transaction()?;
        let mut names = {
            let mut s = tx.prepare("SELECT name FROM profiles")?;
            s.query_map([], |r| r.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?
                .into_iter()
                .map(|s| s.to_lowercase())
                .collect::<BTreeSet<_>>()
        };
        let mut rows = vec![];
        for entry in preview.entries {
            let mut p = entry.profile;
            let mut name = p.name.to_lowercase();
            if names.contains(&name) {
                match policy {
                    ImportPolicy::Reject => {
                        return Err(Error::Usage(format!("Profile collision: {}", p.name)));
                    }
                    ImportPolicy::Rename => {
                        let original = p.name.clone();
                        let mut n = 2;
                        while names.contains(&name) {
                            p.name = format!("{original} ({n})");
                            name = p.name.to_lowercase();
                            n += 1;
                        }
                    }
                    ImportPolicy::ReplaceConfirmed => {
                        if !confirmed {
                            return Err(Error::Usage("Replacement requires confirmation".into()));
                        }
                    }
                }
            }
            p.validate()?;
            names.insert(name);
            rows.push(p);
        }
        if names.len() > 1000 {
            return Err(Error::Limit("1000 profiles".into()));
        }
        for p in &rows {
            tx.execute("INSERT INTO profiles(name,json) VALUES(?1,?2) ON CONFLICT(name) DO UPDATE SET json=excluded.json",params![p.name,serde_json::to_string(p).map_err(|e|Error::Input(e.to_string()))?])?;
        }
        tx.commit()?;
        Ok(rows.len())
    }
}
fn parse(json: &str) -> Result<Vec<Profile>> {
    if json.len() > 1024 * 1024 {
        return Err(Error::Limit("Profile import 1 MiB".into()));
    }
    let rows: Vec<Profile> = serde_json::from_str(json).map_err(|e| Error::Input(e.to_string()))?;
    if rows.len() > 1000 {
        return Err(Error::Limit("1000 profiles".into()));
    }
    for p in &rows {
        p.validate()?;
        if p.builtin
            || builtins()
                .iter()
                .any(|b| b.name.eq_ignore_ascii_case(&p.name))
        {
            return Err(Error::Usage("Cannot import built-in profile".into()));
        }
    }
    Ok(rows)
}
