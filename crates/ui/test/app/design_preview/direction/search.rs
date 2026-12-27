use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub(super) fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for item in fs::read_dir(dir)? {
        let entry = item?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_str().unwrap_or_default();

        if entry.file_type()?.is_dir() {
            if matches!(name, ".git" | "target" | "node_modules") {
                continue;
            }
            collect_files(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}
