use std::fs::{self, DirEntry};
use std::io;
use std::path::{Path, PathBuf};

use super::DriveError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalFolder {
    pub name: String,
    pub path: PathBuf,
    pub entries: Vec<LocalEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalEntry {
    File(LocalFile),
    Folder(LocalFolder),
    Unreadable(UnreadableEntry),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalFile {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadableEntry {
    pub name: String,
    pub is_folder: bool,
    pub reason: String,
}

impl LocalFolder {
    pub fn file_count(&self) -> usize {
        self.entries
            .iter()
            .map(|entry| match entry {
                LocalEntry::File(_) => 1,
                LocalEntry::Folder(folder) => folder.file_count(),
                LocalEntry::Unreadable(_) => 0,
            })
            .sum()
    }

    pub fn total_bytes(&self) -> u64 {
        self.entries
            .iter()
            .map(|entry| match entry {
                LocalEntry::File(file) => file.size,
                LocalEntry::Folder(folder) => folder.total_bytes(),
                LocalEntry::Unreadable(_) => 0,
            })
            .sum()
    }
}

impl LocalEntry {
    pub fn name(&self) -> &str {
        match self {
            Self::File(file) => &file.name,
            Self::Folder(folder) => &folder.name,
            Self::Unreadable(entry) => &entry.name,
        }
    }
}

pub fn scan_local_folder(path: &Path) -> Result<LocalFolder, DriveError> {
    let path = fs::canonicalize(path).map_err(DriveError::Io)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            DriveError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} has no UTF-8 folder name", path.display()),
            ))
        })?
        .to_string();
    scan_folder(name, path).map_err(DriveError::Io)
}

fn scan_folder(name: String, path: PathBuf) -> io::Result<LocalFolder> {
    let mut entries = fs::read_dir(&path)?
        .map(|entry| entry.map(scan_entry))
        .collect::<io::Result<Vec<_>>>()?;
    entries.sort_by(|left, right| left.name().cmp(right.name()));
    Ok(LocalFolder {
        name,
        path,
        entries,
    })
}

fn scan_entry(entry: DirEntry) -> LocalEntry {
    let path = entry.path();
    let Ok(name) = entry.file_name().into_string() else {
        return unreadable(
            entry.file_name().to_string_lossy().into_owned(),
            false,
            "file name is not valid UTF-8".into(),
        );
    };
    let is_symlink = entry
        .file_type()
        .map(|file_type| file_type.is_symlink())
        .unwrap_or(false);
    let metadata = match fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) => return unreadable(name, false, error.to_string()),
    };

    if metadata.is_dir() && is_symlink {
        return unreadable(
            name,
            true,
            "symbolic links to folders are not followed".into(),
        );
    }
    if metadata.is_dir() {
        return match scan_folder(name.clone(), path) {
            Ok(folder) => LocalEntry::Folder(folder),
            Err(error) => unreadable(name, true, error.to_string()),
        };
    }
    if !metadata.is_file() {
        return unreadable(name, false, "not a regular file".into());
    }
    if let Err(error) = fs::File::open(&path) {
        return unreadable(name, false, error.to_string());
    }
    LocalEntry::File(LocalFile {
        name,
        path,
        size: metadata.len(),
    })
}

fn unreadable(name: String, is_folder: bool, reason: String) -> LocalEntry {
    LocalEntry::Unreadable(UnreadableEntry {
        name,
        is_folder,
        reason,
    })
}
