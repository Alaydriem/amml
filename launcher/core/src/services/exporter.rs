use crate::{ExportItem, LauncherError};
use amml_gdk::GdkError;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

// Writes one world or pack folder as a zip the game opens: the folder's content at the root. The zip is written to
// `<dest>.part` and renamed when it is complete, so a cut-off export never leaves a file that looks finished.
pub struct Exporter;

impl Default for Exporter {
    fn default() -> Self {
        Self::new()
    }
}

impl Exporter {
    const CHUNK: usize = 1024 * 1024;
    // entries from this size get zip64 headers: deflate can make data that does not compress a little larger
    const LARGE_ENTRY: u64 = 3 * 1024 * 1024 * 1024 + 512 * 1024 * 1024;
    const RESERVED: [&'static str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1",
        "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];

    pub fn new() -> Exporter {
        Exporter
    }

    // A file name Windows accepts, from a world or pack name.
    pub fn file_name(name: &str, item: ExportItem) -> String {
        let cleaned: String =
            name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
        let mut stem = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
        if stem.is_empty() {
            stem = item.fallback().to_string();
        }
        let base = stem.split('.').next().unwrap_or_default().to_uppercase();
        if Self::RESERVED.contains(&base.as_str()) {
            stem.push('_');
        }
        format!("{stem}.{}", item.extension())
    }

    // the bytes of the files in a folder and its subfolders
    pub fn size(folder: &Path) -> Result<u64, LauncherError> {
        let mut entries = Vec::new();
        Self::walk(folder, folder, &mut entries)?;
        Ok(entries.iter().map(|(_, _, size)| *size).sum())
    }

    // The bytes of the files written. `on_bytes` gets (done, total); a cancel removes the part file.
    pub fn export(
        &self,
        folder: &Path,
        dest: &Path,
        on_bytes: &mut dyn FnMut(u64, u64),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<u64, LauncherError> {
        let mut entries = Vec::new();
        Self::walk(folder, folder, &mut entries)?;
        let total: u64 = entries.iter().map(|(_, _, size)| *size).sum();
        let part = Self::part_path(dest);
        let result = Self::write(&part, &entries, total, on_bytes, cancelled);
        match result {
            Ok(written) => match std::fs::rename(&part, dest) {
                Ok(()) => Ok(written),
                Err(error) => {
                    let _ = std::fs::remove_file(&part);
                    Err(error.into())
                }
            },
            Err(error) => {
                let _ = std::fs::remove_file(&part);
                Err(error)
            }
        }
    }

    fn part_path(dest: &Path) -> PathBuf {
        let mut name = dest.file_name().unwrap_or_default().to_os_string();
        name.push(".part");
        dest.with_file_name(name)
    }

    // (path, name in the zip, size) for every file and (path, name ending in `/`, 0) for every folder, in name order
    fn walk(root: &Path, at: &Path, out: &mut Vec<(PathBuf, String, u64)>) -> Result<(), LauncherError> {
        let mut children: Vec<_> = std::fs::read_dir(at)?.collect::<Result<_, _>>()?;
        children.sort_by_key(|entry| entry.file_name());
        for child in children {
            let path = child.path();
            let relative = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            let kind = child.file_type()?;
            if kind.is_dir() {
                out.push((path.clone(), format!("{relative}/"), 0));
                Self::walk(root, &path, out)?;
            } else if kind.is_file() {
                out.push((path, relative, child.metadata()?.len()));
            }
        }
        Ok(())
    }

    fn write(
        part: &Path,
        entries: &[(PathBuf, String, u64)],
        total: u64,
        on_bytes: &mut dyn FnMut(u64, u64),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<u64, LauncherError> {
        let bad = |error: zip::result::ZipError| LauncherError::BadArchive {
            file: part.to_path_buf(),
            reason: error.to_string(),
        };
        let mut writer = ZipWriter::new(File::create(part)?);
        let mut done = 0;
        let mut buffer = vec![0u8; Self::CHUNK];
        on_bytes(0, total);
        for (path, name, size) in entries {
            if cancelled() {
                return Err(LauncherError::Gdk(GdkError::Cancelled));
            }
            if name.ends_with('/') {
                writer.add_directory(name.as_str(), SimpleFileOptions::default()).map_err(bad)?;
                continue;
            }
            let options = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated)
                .large_file(*size >= Self::LARGE_ENTRY);
            writer.start_file(name.as_str(), options).map_err(bad)?;
            let mut file = File::open(path)?;
            loop {
                let read = file.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                writer.write_all(&buffer[..read])?;
                done += read as u64;
                on_bytes(done, total);
                if cancelled() {
                    return Err(LauncherError::Gdk(GdkError::Cancelled));
                }
            }
        }
        writer.finish().map_err(bad)?;
        Ok(done)
    }
}
