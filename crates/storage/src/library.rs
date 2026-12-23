//! Keep the writer lock across the entire read, modify and replace operation.
use std::{
    fs::{DirBuilder, File, OpenOptions},
    io::{self, BufWriter, Write as _},
    path::Path,
};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};

pub struct LibraryWriter<'a> {
    path: &'a Path,
    parent: &'a Path,
    _lock: File,
}

impl<'a> LibraryWriter<'a> {
    pub fn lock(path: &'a Path) -> io::Result<Self> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut directories = DirBuilder::new();
        directories.recursive(true);
        #[cfg(unix)]
        directories.mode(0o700);
        directories.create(parent)?;

        // Replacing the data file must not change the inode that writers lock.
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        options.mode(0o600);
        let lock = options.open(path.with_added_extension("lock"))?;
        lock.lock()?;
        Ok(Self {
            path,
            parent,
            _lock: lock,
        })
    }

    pub fn write(&self, value: &impl serde::Serialize, pretty: bool) -> io::Result<()> {
        let mut temporary = tempfile::NamedTempFile::new_in(self.parent)?;
        {
            let mut writer = BufWriter::new(temporary.as_file_mut());
            if pretty {
                serde_json::to_writer_pretty(&mut writer, value)?;
                writer.write_all(b"\n")?;
            } else {
                serde_json::to_writer(&mut writer, value)?;
            }
            writer.flush()?;
        }
        temporary.as_file().sync_all()?;
        temporary.persist(self.path)?;
        Ok(())
    }
}
