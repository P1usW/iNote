//! Device-local media, deliberately excluded from records, profile snapshots and ZIP.
use super::*;

pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS local_media(
 profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
 id TEXT NOT NULL, kind TEXT NOT NULL, data TEXT NOT NULL,
 PRIMARY KEY(profile,id));",
    )?;
    Ok(())
}
impl Store {
    pub fn media_list(&self, profile: &str, kind: &str) -> Result<Value> {
        let _guard = self.lock()?;
        ensure!(self.active_profile()? == profile, "sessionChanged");
        let mut query = self.db.prepare(
            "SELECT data FROM local_media WHERE profile=? AND kind=? ORDER BY rowid DESC",
        )?;
        let raw = query.query_map(params![profile, kind], |r| r.get::<_, String>(0))?;
        let rows = raw
            .map(|v| Ok(serde_json::from_str::<Value>(&v?)?))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Array(rows))
    }

    pub fn media_root(&self, profile: &str, id: &str, kind: &str) -> Result<PathBuf> {
        let _guard = self.lock()?;
        ensure!(self.active_profile()? == profile, "sessionChanged");
        ensure!(Uuid::parse_str(id)?.to_string() == id, "invalidPath");
        ensure!(
            self.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM local_media WHERE profile=? AND id=? AND kind=?)",
                params![profile, id, kind],
                |r| r.get::<_, bool>(0)
            )?,
            "missingFile"
        );
        let path = self.media_parent(profile)?.join(id);
        files::checked(&path)?;
        Ok(path)
    }

    pub(super) fn media_parent(&self, profile: &str) -> Result<PathBuf> {
        ensure!(
            Uuid::parse_str(profile)?.to_string() == profile,
            "invalidPath"
        );
        let base = self.directory.parent().unwrap().join("media");
        fs::create_dir_all(&base)?;
        files::checked(&base)?;
        let parent = base.join(profile);
        fs::create_dir_all(&parent)?;
        files::checked(&parent)?;
        Ok(parent)
    }

    pub fn save_media(
        &self,
        profile: &str,
        kind: &str,
        row: &Value,
        new: bool,
        bytes: Option<&[u8]>,
    ) -> Result<()> {
        let _guard = self.lock()?;
        ensure!(self.active_profile()? == profile, "sessionChanged");
        let id = row["id"].as_str().unwrap_or_default();
        ensure!(
            Uuid::parse_str(id)?.to_string() == id && matches!(kind, "audio" | "screen"),
            "invalidPath"
        );
        let text = row.to_string();
        ensure!(text.len() <= 16 * 1024 * 1024, "invalidToolData");
        if new {
            let parent = self.media_parent(profile)?;
            let dir = parent.join(id);
            let stage = tempfile::Builder::new()
                .prefix(".inote-stage-")
                .tempdir_in(&self.directory)?;
            let next = stage.path().join("new");
            fs::create_dir(&next)?;
            if let Some(data) = bytes {
                fs::write(next.join("image.png"), data)?;
            }
            self.publish(stage, vec![(next, dir)], || {
                self.db.execute(
                    "INSERT INTO local_media VALUES(?,?,?,?)",
                    params![profile, id, kind, text],
                )?;
                Ok(())
            })?;
        } else {
            ensure!(
                kind == "audio"
                    && self.db.execute(
                        "UPDATE local_media SET data=? WHERE profile=? AND id=? AND kind=?",
                        params![text, profile, id, kind]
                    )? == 1,
                "missingFile"
            );
        }
        Ok(())
    }

    pub fn discard_recording(&self, profile: &str, id: &str, asset: &str) -> Result<()> {
        let dir = self.media_root(profile, id, "audio")?;
        let _guard = self.lock()?;
        ensure!(Uuid::parse_str(asset)?.to_string() == asset, "invalidPath");
        let saved: String = self.db.query_row(
            "SELECT data FROM local_media WHERE profile=? AND id=? AND kind='audio'",
            params![profile, id],
            |r| r.get(0),
        )?;
        let row: Value = serde_json::from_str(&saved)?;
        for field in ["assets", "clips"] {
            ensure!(
                row[field]
                    .as_array()
                    .is_some_and(|items| items.iter().all(|v| v["asset"] != asset)),
                "invalidToolData"
            );
        }

        for ext in ["pcm", "source"] {
            let path = files::child(&dir, &format!("{asset}.{ext}"))?;
            if path.try_exists()? {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    pub fn delete_media(&self, profile: &str, id: &str, kind: &str) -> Result<()> {
        let dir = self.media_root(profile, id, kind)?;
        let _guard = self.lock()?;
        let stage = tempfile::Builder::new()
            .prefix(".inote-stage-")
            .tempdir_in(&self.directory)?;
        let old = stage.path().join("old");
        self.publish(stage, vec![(dir, old)], || {
            ensure!(
                self.db.execute(
                    "DELETE FROM local_media WHERE profile=? AND id=? AND kind=?",
                    params![profile, id, kind]
                )? == 1,
                "missingFile"
            );
            Ok(())
        })
    }
}
