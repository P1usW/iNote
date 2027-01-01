use super::*;
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};

// Never delete or replace this file. Closing the handle releases the OS lock even after a crash.
pub(super) fn lock(path: &Path) -> Result<fs::File> {
    let handle = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path.join("workspace.lock"))?;
    let start = Instant::now();
    loop {
        match handle.try_lock() {
            Ok(()) => return Ok(handle),
            Err(fs::TryLockError::WouldBlock) if start.elapsed() < Duration::from_secs(10) => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err(_) => bail!("storageBusy"),
        }
    }
}

pub(super) fn draft_version(uid: &str, content: &str) -> String {
    format!(
        "{:x}",
        Sha256::new()
            .chain_update(uid)
            .chain_update(content)
            .finalize()
    )
}

impl Store {
    pub(super) fn lock(&self) -> Result<fs::File> {
        let guard = lock(self.directory.parent().unwrap())?;
        self.recover_transfer()?;
        self.recover_system()?;
        Ok(guard)
    }

    pub(super) fn external_revision(&self) -> Result<i64> {
        Ok(self.db.query_row(
            "SELECT COALESCE((SELECT external FROM mcp_state WHERE profile=?),0)",
            [self.active_profile()?],
            |r| r.get(0),
        )?)
    }

    pub(super) fn bump(&self, profile: &str, agent: bool) -> Result<()> {
        self.db.execute("INSERT INTO mcp_state(profile,revision,external) VALUES(?,1,?)
            ON CONFLICT(profile) DO UPDATE SET revision=revision+1, external=external+excluded.external",params![profile,agent])?;
        Ok(())
    }

    pub(super) fn changes_data(req: &Request) -> bool {
        !matches!(
            req,
            Request::Bootstrap
                | Request::QuickContext
                | Request::LocalState { .. }
                | Request::SaveLocal { .. }
                | Request::IndexBatch
                | Request::Search { .. }
                | Request::Trash
                | Request::Inbox
                | Request::ExpireTrash
                | Request::PurgeTrash { .. }
                | Request::Agents { .. }
                | Request::Revision
                | Request::Login { .. }
                | Request::Logout
                | Request::Settings { .. }
                | Request::DeleteProfile { .. }
                | Request::MarkOpened { .. }
                | Request::TodaySummary { .. }
                | Request::ListRecords { .. }
                | Request::DiaryPhoto { .. }
                | Request::Recordings { .. }
                | Request::ListCalendarEvents { .. }
                | Request::CalendarExceptions
                | Request::PreviewRule { .. }
                | Request::ListReminders
                | Request::List
                | Request::Properties { .. }
                | Request::Reveal { .. }
                | Request::ExportFolder { .. }
                | Request::Read { .. }
                | Request::ReadDraft { .. }
                | Request::ExportZip
        )
    }

    pub(super) fn read_draft(&self, folder: &str, name: &str) -> Result<Value> {
        let profile = self.active_profile()?;
        let root = self.directory.join(profile);
        let catalog = Catalog {
            db: &self.db,
            profile,
            root: &root,
        };
        let content = fs::read_to_string(files::item_path(&root, folder, Some(name))?)?;
        files::validate_content(name, &content)?;
        catalog.metadata(folder, name)?;
        let (uid, _) = catalog.identity(folder, name)?;
        Ok(json!({"uid":uid,"version":draft_version(&uid,&content),"content":content}))
    }

    pub(super) fn create_with_content(
        &mut self,
        folder: &str,
        name: &str,
        content: &str,
    ) -> Result<Value> {
        let profile = self.active_profile()?.to_owned();
        let root = self.directory.join(&profile);
        files::validate_content(name, content)?;
        let path = files::child(&files::directory(&root, Some(folder))?, name)?;
        ensure!(!path.try_exists()?, "alreadyExists");
        let tx = self.db.transaction()?;
        let catalog = Catalog {
            db: &tx,
            profile: &profile,
            root: &root,
        };
        catalog.record_new(folder, name)?;
        let (uid, _) = catalog.identity(folder, name)?;
        files::write(&path, content, true)?;
        tx.commit()?;
        Ok(json!(uid))
    }
}
