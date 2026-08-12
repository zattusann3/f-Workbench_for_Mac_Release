use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "save path has no parent"))?;
    fs::create_dir_all(parent)?;

    let permissions = match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "save target is not a regular file",
                ));
            }
            Some(metadata.permissions())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };

    let temporary_path = temporary_sibling_path(path, "atomic-write")?;
    let result = (|| {
        let mut temporary = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary_path)?;
        if let Some(permissions) = permissions {
            temporary.set_permissions(permissions)?;
        }
        temporary.write_all(bytes)?;
        temporary.flush()?;
        temporary.sync_all()?;
        fs::rename(&temporary_path, path)?;
        // The replacement is already committed at this point. Directory sync improves
        // crash durability where the OS supports it, but must not turn a successful
        // replacement into an ambiguous error that could trigger a second write.
        let _ = sync_parent_directory(parent);
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary_path);
    }
    result
}

pub fn temporary_sibling_path(path: &Path, purpose: &str) -> io::Result<PathBuf> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "save path has no parent"))?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "save path has no file name"))?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| io::Error::other("system clock is before Unix epoch"))?
        .as_nanos();
    Ok(parent.join(format!(
        ".{file_name}.fworkbench-{purpose}-{}-{timestamp}",
        std::process::id()
    )))
}

#[cfg(unix)]
fn sync_parent_directory(parent: &Path) -> io::Result<()> {
    fs::File::open(parent)?.sync_all()
}

#[cfg(not(unix))]
fn sync_parent_directory(_parent: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_directory() -> PathBuf {
        std::env::temp_dir().join(format!(
            "f-workbench-safe-fs-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ))
    }

    #[test]
    fn atomic_write_replaces_a_regular_file() {
        let directory = temporary_directory();
        fs::create_dir_all(&directory).expect("create directory");
        let path = directory.join("settings.json");
        fs::write(&path, "old").expect("write old file");

        atomic_write(&path, b"new").expect("replace file");

        assert_eq!(fs::read_to_string(&path).expect("read new file"), "new");
        assert_eq!(
            fs::read_dir(&directory)
                .expect("read directory")
                .filter_map(Result::ok)
                .count(),
            1
        );
        let _ = fs::remove_dir_all(directory);
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_refuses_a_symbolic_link_target() {
        use std::os::unix::fs::symlink;

        let directory = temporary_directory();
        fs::create_dir_all(&directory).expect("create directory");
        let outside = directory.join("outside.txt");
        let link = directory.join("settings.json");
        fs::write(&outside, "outside").expect("write outside file");
        symlink(&outside, &link).expect("create link");

        assert!(atomic_write(&link, b"replacement").is_err());
        assert_eq!(
            fs::read_to_string(&outside).expect("read outside file"),
            "outside"
        );
        let _ = fs::remove_dir_all(directory);
    }
}
