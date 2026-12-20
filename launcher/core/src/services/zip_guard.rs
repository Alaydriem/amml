use crate::{LauncherError, ZipLimits};
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

// The rules every archive the launcher unpacks must follow, and the one way it unpacks them.
pub struct ZipGuard;

impl ZipGuard {
    const COPY_BLOCK: usize = 64 * 1024;

    // Every entry as (index, relative path). An entry that could leave the target folder, or an archive that is
    // too big, is refused.
    pub fn entries<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        limits: &ZipLimits,
    ) -> Result<Vec<(usize, PathBuf)>, LauncherError> {
        if archive.len() > limits.max_entries {
            return Err(Self::bad(PathBuf::new(), format!("has more than {} entries", limits.max_entries)));
        }
        let mut found = Vec::with_capacity(archive.len());
        let mut unpacked: u64 = 0;
        for index in 0..archive.len() {
            let entry = archive.by_index_raw(index).map_err(|error| Self::bad(PathBuf::new(), error.to_string()))?;
            let name = entry.name().map_err(|error| Self::bad(PathBuf::new(), error.to_string()))?.to_string();
            let path = Self::relative(&name)?;
            if entry.is_symlink() {
                return Err(Self::bad(path, "is a symbolic link".to_string()));
            }
            unpacked = unpacked.saturating_add(entry.size());
            if unpacked > limits.max_unpacked {
                return Err(Self::bad(PathBuf::new(), format!("unpacks to more than {} bytes", limits.max_unpacked)));
            }
            found.push((index, path));
        }
        Ok(found)
    }

    // Writes the entries below `prefix` into `dest`, without the prefix. The bytes written are counted, not trusted.
    pub fn extract<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        entries: &[(usize, PathBuf)],
        prefix: &Path,
        dest: &Path,
        limits: &ZipLimits,
    ) -> Result<(), LauncherError> {
        Self::extract_with(archive, entries, prefix, dest, limits, &mut |_| true)
    }

    // As `extract`, and `on_block` hears the bytes of each block written; when it answers false the extract stops
    // with an error and the caller removes what was written.
    pub fn extract_with<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        entries: &[(usize, PathBuf)],
        prefix: &Path,
        dest: &Path,
        limits: &ZipLimits,
        on_block: &mut dyn FnMut(u64) -> bool,
    ) -> Result<(), LauncherError> {
        std::fs::create_dir_all(dest)?;
        let mut unpacked: u64 = 0;
        for (index, path) in entries {
            let Ok(relative) = path.strip_prefix(prefix) else {
                continue;
            };
            if relative.as_os_str().is_empty() {
                continue;
            }
            let target = dest.join(relative);
            let mut entry = archive.by_index(*index).map_err(|error| Self::bad(path.clone(), error.to_string()))?;
            if entry.is_dir() {
                std::fs::create_dir_all(&target)?;
                continue;
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let declared = entry.size();
            let mut out = File::create(&target)?;
            let mut written: u64 = 0;
            let mut block = vec![0u8; Self::COPY_BLOCK];
            loop {
                let read = entry.read(&mut block).map_err(|error| Self::bad(path.clone(), error.to_string()))?;
                if read == 0 {
                    break;
                }
                written += read as u64;
                unpacked += read as u64;
                if written > declared || unpacked > limits.max_unpacked {
                    return Err(Self::bad(path.clone(), "is larger than the archive says".to_string()));
                }
                out.write_all(&block[..read])?;
                if !on_block(read as u64) {
                    return Err(LauncherError::Gdk(amml_gdk::GdkError::Cancelled));
                }
            }
            out.flush()?;
        }
        Ok(())
    }

    // Reads one entry into memory. The entry may not be larger than `limit`.
    pub fn read_entry<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        index: usize,
        limit: u64,
    ) -> Result<Vec<u8>, LauncherError> {
        let mut entry = archive.by_index(index).map_err(|error| Self::bad(PathBuf::new(), error.to_string()))?;
        let name = PathBuf::from(entry.name().map(|name| name.to_string()).unwrap_or_default());
        if entry.size() > limit {
            return Err(Self::bad(name, format!("is larger than {limit} bytes")));
        }
        let mut bytes = Vec::new();
        entry
            .by_ref()
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| Self::bad(name.clone(), error.to_string()))?;
        if bytes.len() as u64 > limit {
            return Err(Self::bad(name, format!("is larger than {limit} bytes")));
        }
        Ok(bytes)
    }

    pub fn bad(file: PathBuf, reason: String) -> LauncherError {
        LauncherError::BadArchive { file, reason }
    }

    // the path of an entry, or an error when the name is anything but a plain relative path
    fn relative(name: &str) -> Result<PathBuf, LauncherError> {
        let refuse = |reason: &str| Self::bad(PathBuf::from(name), reason.to_string());
        if name.contains('\\') {
            return Err(refuse("uses a backslash"));
        }
        if name.starts_with('/') {
            return Err(refuse("is an absolute path"));
        }
        if name.chars().any(char::is_control) {
            return Err(refuse("has a control character"));
        }
        let trimmed = name.strip_suffix('/').unwrap_or(name);
        let mut path = PathBuf::new();
        for part in trimmed.split('/') {
            if part.is_empty() || part == "." || part == ".." {
                return Err(refuse("leaves its folder"));
            }
            if part.contains(':') {
                return Err(refuse("has a drive prefix"));
            }
            path.push(part);
        }
        Ok(path)
    }
}
