//! All caller-visible paths are read from the index. Validate them again at use time.
use super::Result;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::{
    fs::{self, File, OpenOptions},
    io::Read,
    path::{Component, Path, PathBuf},
};

pub const TEXT_LIMIT: usize = 1024 * 1024;
pub const DOC_LIMIT: usize = 24 * 1024 * 1024;

fn excluded(name: &str) -> bool {
    let s = name.to_lowercase();
    let base = s.split('.').next().unwrap_or_default();
    name.is_empty()
        || name.ends_with([' ', '.'])
        || name.contains(['\\', '/', ':', '\0'])
        || name.chars().any(|c| c.is_control())
        || s.starts_with('.')
        || matches!(base, "nul" | "aux" | "prn" | "con" | "conin$" | "conout$")
        || (base.len() == 4
            && (base.starts_with("com") || base.starts_with("lpt"))
            && base.chars().last().is_some_and(char::is_numeric))
        || matches!(
            s.as_str(),
            "node_modules"
                | "dist"
                | "build"
                | "target"
                | "out"
                | "bin"
                | "obj"
                | "release"
                | "debug"
                | "venv"
                | "__pycache__"
                | "coverage"
                | "cache"
                | "appdata"
                | "windows"
                | "program files"
                | "program files (x86)"
                | "programdata"
                | "user data"
                | "local storage"
                | "cookies"
                | "login data"
                | "history"
                | "system volume information"
                | "$recycle.bin"
                | "id_rsa"
                | "id_ed25519"
                | "id_dsa"
                | "id_ecdsa"
                | "shadow"
                | "passwd"
                | "keychain"
        )
        || [
            "credential",
            "secret",
            "private_key",
            "private-key",
            "access_token",
            "password",
            "api_key",
            "apikey",
        ]
        .iter()
        .any(|p| s.contains(p))
        || matches!(
            s.rsplit('.').next().unwrap_or_default(),
            "env"
                | "pem"
                | "key"
                | "pfx"
                | "p12"
                | "jks"
                | "der"
                | "crt"
                | "cer"
                | "kdbx"
                | "token"
                | "sqlite"
                | "sqlite3"
                | "db"
                | "keystore"
                | "gguf"
                | "safetensors"
        )
}

fn validate(relative: &str) -> Result<()> {
    if relative.len() > 1500
        || relative.split('/').count() > 32
        || relative.split('/').any(excluded)
        || !Path::new(relative)
            .components()
            .all(|p| matches!(p, Component::Normal(_)))
    {
        return Err("Excluded or invalid workspace path.".into());
    }
    Ok(())
}

#[cfg(windows)]
fn is_reparse(attributes: u32) -> bool {
    attributes & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT != 0
}
#[cfg(all(test, windows))]
#[test]
fn rejects_file_and_directory_symlink_attributes() {
    use windows_sys::Win32::Storage::FileSystem::*;
    assert!(is_reparse(
        FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_ARCHIVE
    ));
    assert!(is_reparse(
        FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY
    ));
    assert!(!is_reparse(FILE_ATTRIBUTE_DIRECTORY));
}
#[cfg(windows)]
fn handle(path: &Path, directory: bool, write: bool) -> Result<(File, String)> {
    use std::os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    };
    use windows_sys::Win32::Storage::FileSystem::*;
    let mut options = OpenOptions::new();
    options
        .read(true)
        .write(write)
        .share_mode(if directory {
            FILE_SHARE_READ | FILE_SHARE_WRITE
        } else {
            FILE_SHARE_READ
        })
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS);
    let file = options.open(path).map_err(|e| e.to_string())?;
    let m = file.metadata().map_err(|e| e.to_string())?;
    if is_reparse(m.file_attributes()) || (if directory { !m.is_dir() } else { !m.is_file() }) {
        return Err("Reparse point or unsupported entry.".into());
    }
    // SAFETY: the live file owns the handle and info is writable for the duration of the call.
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || (!directory && info.nNumberOfLinks != 1)
    {
        return Err("Unverified or linked file.".into());
    }
    Ok((
        file,
        format!(
            "{}-{}-{}",
            info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
        ),
    ))
}
#[cfg(not(windows))]
fn handle(path: &Path, directory: bool, write: bool) -> Result<(File, String)> {
    use std::os::unix::fs::MetadataExt;
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if metadata.is_symlink()
        || directory != metadata.is_dir()
        || (!directory && (!metadata.is_file() || metadata.nlink() != 1))
    {
        return Err("Unsupported entry.".into());
    }
    Ok((
        OpenOptions::new()
            .read(true)
            .write(write)
            .open(path)
            .map_err(|e| e.to_string())?,
        format!("{}-{}", metadata.dev(), metadata.ino()),
    ))
}

pub struct Root {
    pub path: PathBuf,
    pub identity: String,
    // Hold ancestor directory handles without DELETE sharing for the entire operation.
    _guards: Vec<File>,
}
impl Root {
    pub fn authorize(input: &Path) -> Result<Self> {
        if !input.is_absolute()
            || input.parent().is_none()
            || input
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
        {
            return Err("Select a specific local project folder.".into());
        }
        #[cfg(windows)]
        {
            use std::path::Prefix;
            use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
            let Some(Component::Prefix(prefix)) = input.components().next() else {
                return Err("Use a local drive.".into());
            };
            let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
                return Err("Use a local drive.".into());
            };
            let root = [letter as u16, b':' as u16, b'\\' as u16, 0];
            // SAFETY: root is a NUL-terminated UTF-16 drive root. Only removable
            // and fixed drives qualify, excluding network shares mapped to letters.
            if !matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3) {
                return Err("Choose a local fixed or removable drive.".into());
            }
        }
        let mut guards = vec![];
        let mut identity = String::new();
        for dir in input
            .ancestors()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .filter(|p| p.parent().is_some())
        {
            let name = dir
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or("Invalid directory.")?;
            if excluded(name) {
                return Err(format!("Excluded directory: {name}"));
            }
            let (f, key) = handle(dir, true, false)?;
            guards.push(f);
            identity = key;
        }
        let path = fs::canonicalize(input).map_err(|e| e.to_string())?;
        if path.to_str().is_none() || handle(&path, true, false)?.1 != identity {
            return Err("Folder identity changed.".into());
        }
        Ok(Self {
            path,
            identity,
            _guards: guards,
        })
    }
    pub fn reopen(path: &str, expected: &str) -> Result<Self> {
        let r = Self::authorize(Path::new(path))?;
        if r.identity != expected {
            return Err("Project folder replaced. Add it again.".into());
        }
        Ok(r)
    }
    fn rules(&self, dir: &Path) -> Result<Vec<Gitignore>> {
        let mut rules = Vec::new();
        for name in [".gitignore", ".ignore", ".arkaignore"] {
            let p = dir.join(name);
            match fs::symlink_metadata(&p) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.to_string()),
                _ => (),
            }
            let (file, _) = handle(&p, false, false)?;
            let bytes = read_limited(&file, 128 * 1024)?;
            let mut builder = GitignoreBuilder::new(dir);
            builder
                .case_insensitive(cfg!(windows))
                .map_err(|e| e.to_string())?;
            for line in std::str::from_utf8(&bytes)
                .map_err(|_| "Non-UTF8 ignore file.")?
                .lines()
            {
                builder
                    .add_line(Some(p.clone()), line)
                    .map_err(|e| e.to_string())?;
            }
            rules.push(builder.build().map_err(|e| e.to_string())?);
        }
        Ok(rules)
    }
    pub fn open(&self, relative: &str, write: bool) -> Result<File> {
        validate(relative)?;
        let mut path = self.path.clone();
        let mut guards = vec![];
        let mut rules = vec![];
        let mut parts = relative.split('/').peekable();
        while let Some(part) = parts.next() {
            rules.extend(self.rules(&path)?);
            path.push(part);
            let directory = parts.peek().is_some();
            if ignored(&rules, &path, directory) {
                return Err("File is now ignored. Refresh the project.".into());
            }
            let (file, _) = handle(&path, directory, write)?;
            if !directory {
                return Ok(file);
            }
            guards.push(file);
        }
        Err("Invalid path.".into())
    }
    pub fn git_index(&self) -> Option<Vec<u8>> {
        let git = self.path.join(".git");
        let _guard = handle(&git, true, false).ok()?;
        let (f, _) = handle(&git.join("index"), false, false).ok()?;
        read_limited(&f, 8 * 1024 * 1024).ok()
    }
    pub fn walk(&self, mut visit: impl FnMut(&str, &File) -> Result<()>) -> Result<usize> {
        let mut walked = Walk {
            root: self,
            rules: vec![],
            visited: 0,
            skipped: 0,
        };
        walked.dir(&self.path, &mut visit)?;
        Ok(walked.skipped)
    }
}
fn ignored(rules: &[Gitignore], path: &Path, dir: bool) -> bool {
    rules
        .iter()
        .rev()
        .map(|r| r.matched(path, dir))
        .find(|m| !m.is_none())
        .is_some_and(|m| m.is_ignore())
}
struct Walk<'a> {
    root: &'a Root,
    rules: Vec<Gitignore>,
    visited: usize,
    skipped: usize,
}
impl Walk<'_> {
    fn dir(
        &mut self,
        folder: &Path,
        visit: &mut impl FnMut(&str, &File) -> Result<()>,
    ) -> Result<()> {
        let depth = self.rules.len();
        self.rules.extend(self.root.rules(folder)?);
        for item in fs::read_dir(folder).map_err(|e| e.to_string())? {
            self.visited += 1;
            if self.visited > 30000 {
                return Err("More than 30,000 entries. Choose a smaller folder.".into());
            }
            let item = item.map_err(|e| e.to_string())?;
            let path = item.path();
            let Some(name) = path
                .strip_prefix(&self.root.path)
                .ok()
                .and_then(Path::to_str)
            else {
                continue;
            };
            let rel = name.replace('\\', "/");
            if validate(&rel).is_err() {
                self.skipped += 1;
                continue;
            }
            let directory = item.file_type().map_err(|e| e.to_string())?.is_dir();
            if ignored(&self.rules, &path, directory) {
                self.skipped += 1;
                continue;
            }
            let Ok((f, _)) = handle(&path, directory, false) else {
                self.skipped += 1;
                continue;
            };
            if directory {
                self.dir(&path, visit)?;
            } else {
                visit(&rel, &f)?;
            }
        }
        self.rules.truncate(depth);
        Ok(())
    }
}
pub fn read_limited(mut file: &File, limit: usize) -> Result<Vec<u8>> {
    if file.metadata().map_err(|e| e.to_string())?.len() > limit as u64 {
        return Err("File size limit exceeded.".into());
    }
    let mut bytes = Vec::new();
    (&mut file)
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err("File size limit exceeded.".into());
    }
    Ok(bytes)
}
