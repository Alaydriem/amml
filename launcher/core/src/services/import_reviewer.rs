use super::{DataReader, FreeSpace, LevelDatReader, PackTexts, ZipGuard};
use crate::{
    DataTarget, FileReview, ImportReview, ItemSource, LauncherError, PackEntry, PackManifest, PackPlace, ReviewItem,
    ReviewStatus, WorldEntry, ZipLimits,
};
use std::fs::File;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use zip::ZipArchive;

// Reads `.mcpack`, `.mcaddon` and `.mcworld` files and says what an import into one target would write. Nothing is
// written and no world is unpacked: sizes come from the zip's central directory.
pub struct ImportReviewer {
    reader: DataReader,
    space: Arc<dyn FreeSpace>,
}

impl ImportReviewer {
    pub const EXTENSIONS: [&'static str; 3] = ["mcpack", "mcaddon", "mcworld"];
    const MANIFEST: &'static str = "manifest.json";
    const LEVEL_DAT: &'static str = "level.dat";
    const LEVEL_NAME: &'static str = "levelname.txt";
    const SMALL_LIMIT: u64 = 4 * 1024 * 1024;

    pub fn new(reader: DataReader, space: Arc<dyn FreeSpace>) -> ImportReviewer {
        ImportReviewer { reader, space }
    }

    pub fn is_import_file(path: &Path) -> bool {
        Self::extension(path).is_some_and(|ext| Self::EXTENSIONS.contains(&ext.as_str()))
    }

    pub fn review(&self, files: &[PathBuf], target: &DataTarget) -> ImportReview {
        let bedrock = target.bedrock();
        let installed: Vec<PackEntry> = self
            .reader
            .packs(&bedrock)
            .into_iter()
            .filter(|pack| matches!(pack.place, PackPlace::Global | PackPlace::Development))
            .collect();
        let worlds = self.reader.worlds(&bedrock);
        let limits = ZipLimits::import(self.space.free_bytes(&target.folder).unwrap_or(0));
        let mut budget = limits.max_unpacked;
        let mut reviews = Vec::new();
        for file in files {
            let mut review = self.review_file(file, &limits, &installed, &worlds);
            let bytes = review.bytes();
            if bytes > budget {
                review = FileReview::refuse(file.clone(), Self::no_space(bytes));
            } else {
                budget -= bytes;
            }
            reviews.push(review);
        }
        ImportReview { target: target.clone(), files: reviews }
    }

    fn review_file(
        &self,
        file: &Path,
        limits: &ZipLimits,
        installed: &[PackEntry],
        worlds: &[WorldEntry],
    ) -> FileReview {
        let path = file.to_path_buf();
        let Some(ext) = Self::extension(file).filter(|ext| Self::EXTENSIONS.contains(&ext.as_str())) else {
            return FileReview::refuse(path, "Not a .mcpack, .mcaddon or .mcworld file.".to_string());
        };
        let not_valid = |why: &str| FileReview::refuse(path.clone(), format!("Not a valid .{ext}: {why}"));
        let Ok(handle) = File::open(file) else {
            return not_valid("the file cannot be read.");
        };
        let Ok(mut archive) = ZipArchive::new(handle) else {
            return not_valid("it is not a zip file.");
        };
        let entries = match ZipGuard::entries(&mut archive, limits) {
            Ok(entries) => entries,
            Err(error) => return Self::refusal(&path, &ext, error),
        };
        let found = match ext.as_str() {
            "mcpack" => Self::packs(&mut archive, &entries, None, installed, worlds),
            "mcworld" => Self::worlds(&mut archive, &entries, None, worlds),
            _ => Self::addon(&mut archive, &entries, limits, installed, worlds),
        };
        match found {
            Ok(items) if items.is_empty() => not_valid(match ext.as_str() {
                "mcpack" => "there is no manifest.json in it.",
                "mcworld" => "there is no level.dat in it.",
                _ => "there is no pack or world in it.",
            }),
            Ok(items) => FileReview { file: path, items, refused: None },
            Err(error) => Self::refusal(&path, &ext, error),
        }
    }

    fn addon<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        entries: &[(usize, PathBuf)],
        limits: &ZipLimits,
        installed: &[PackEntry],
        worlds: &[WorldEntry],
    ) -> Result<Vec<ReviewItem>, LauncherError> {
        let mut items = Self::packs(archive, entries, None, installed, worlds)?;
        items.extend(Self::worlds(archive, entries, None, worlds)?);
        for (index, path) in entries {
            let Some(ext) = Self::extension(path) else {
                continue;
            };
            if ext != "mcpack" && ext != "mcworld" {
                continue;
            }
            let declared = archive.by_index_raw(*index).map(|entry| entry.size()).unwrap_or(0);
            if declared > ZipLimits::NESTED {
                let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
                return Err(LauncherError::NestedTooLarge { name, limit: ZipLimits::NESTED });
            }
            let bytes = ZipGuard::read_entry(archive, *index, ZipLimits::NESTED)?;
            let mut inner = ZipArchive::new(Cursor::new(bytes))
                .map_err(|error| ZipGuard::bad(path.clone(), format!("is not a zip file ({error})")))?;
            let inner_entries = ZipGuard::entries(&mut inner, limits)?;
            let nested = Some(path.clone());
            if ext == "mcpack" {
                items.extend(Self::packs(&mut inner, &inner_entries, nested, installed, worlds)?);
            } else {
                items.extend(Self::worlds(&mut inner, &inner_entries, nested, worlds)?);
            }
        }
        Ok(items)
    }

    // A `manifest.json` at the root makes the archive one pack. Otherwise each top folder with a `manifest.json` is
    // one pack, unless it also holds a `level.dat` (then it is a world).
    fn packs<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        entries: &[(usize, PathBuf)],
        nested: Option<PathBuf>,
        installed: &[PackEntry],
        worlds: &[WorldEntry],
    ) -> Result<Vec<ReviewItem>, LauncherError> {
        let root_manifest = entries.iter().find(|(_, path)| path.as_path() == Path::new(Self::MANIFEST));
        let roots: Vec<(usize, PathBuf)> = match root_manifest {
            Some((index, _)) => vec![(*index, PathBuf::new())],
            None => entries
                .iter()
                .filter(|(_, path)| path.components().count() == 2 && path.ends_with(Self::MANIFEST))
                .filter_map(|(index, path)| path.parent().map(|parent| (*index, parent.to_path_buf())))
                .filter(|(_, prefix)| !entries.iter().any(|(_, path)| *path == prefix.join(Self::LEVEL_DAT)))
                .collect(),
        };
        let mut items = Vec::new();
        for (index, prefix) in roots {
            let manifest = Self::manifest(archive, entries, index, &prefix)?;
            let bytes = Self::size_under(archive, entries, &prefix);
            let status = Self::status(&manifest, installed, worlds);
            items.push(ReviewItem::Pack {
                manifest,
                status,
                source: ItemSource { nested: nested.clone(), prefix },
                bytes,
            });
        }
        Ok(items)
    }

    // A `level.dat` at the root makes the archive one world; otherwise each top folder with a `level.dat` is one.
    fn worlds<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        entries: &[(usize, PathBuf)],
        nested: Option<PathBuf>,
        worlds: &[WorldEntry],
    ) -> Result<Vec<ReviewItem>, LauncherError> {
        let level_at = |prefix: &Path| entries.iter().find(|(_, path)| *path == prefix.join(Self::LEVEL_DAT));
        let prefixes: Vec<PathBuf> = if level_at(Path::new("")).is_some() {
            vec![PathBuf::new()]
        } else {
            entries
                .iter()
                .filter(|(_, path)| path.components().count() == 2 && path.ends_with(Self::LEVEL_DAT))
                .filter_map(|(_, path)| path.parent().map(Path::to_path_buf))
                .collect()
        };
        let mut items = Vec::new();
        for prefix in prefixes {
            let name = match entries.iter().find(|(_, path)| *path == prefix.join(Self::LEVEL_NAME)) {
                Some((index, _)) => {
                    let bytes = ZipGuard::read_entry(archive, *index, Self::SMALL_LIMIT)?;
                    String::from_utf8_lossy(&bytes).trim().to_string()
                }
                None => String::new(),
            };
            let name = if name.is_empty() { Self::fallback_name(&prefix, nested.as_deref()) } else { name };
            let mode = match level_at(&prefix) {
                Some((index, _)) => ZipGuard::read_entry(archive, *index, Self::SMALL_LIMIT)
                    .ok()
                    .and_then(|bytes| LevelDatReader::game_mode_bytes(&bytes)),
                None => None,
            };
            let bytes = Self::size_under(archive, entries, &prefix);
            let name_taken = worlds.iter().any(|world| world.name == name);
            let source = ItemSource { nested: nested.clone(), prefix: prefix.clone() };
            items.push(ReviewItem::World { name, bytes, mode, name_taken, source: source.clone() });
            for sub in ["resource_packs", "behavior_packs"] {
                let base = prefix.join(sub);
                let inner: Vec<(usize, PathBuf)> = entries
                    .iter()
                    .filter(|(_, path)| {
                        path.strip_prefix(&base)
                            .is_ok_and(|rest| rest.components().count() == 2 && rest.ends_with(Self::MANIFEST))
                    })
                    .cloned()
                    .collect();
                for (index, path) in inner {
                    let prefix = path.parent().map(Path::to_path_buf).unwrap_or_default();
                    let Ok(manifest) = Self::manifest(archive, entries, index, &prefix) else {
                        continue;
                    };
                    items.push(ReviewItem::Pack {
                        manifest,
                        status: ReviewStatus::StaysInWorld,
                        source: ItemSource { nested: nested.clone(), prefix },
                        bytes: 0,
                    });
                }
            }
        }
        Ok(items)
    }

    fn status(manifest: &PackManifest, installed: &[PackEntry], worlds: &[WorldEntry]) -> ReviewStatus {
        let same = |place: PackPlace| {
            installed.iter().filter_map(move |pack| match &pack.manifest {
                Some(found) if found.uuid == manifest.uuid && pack.place == place => Some(found.version),
                _ => None,
            })
        };
        let linked = installed
            .iter()
            .any(|pack| pack.linked && pack.manifest.as_ref().is_some_and(|found| found.uuid == manifest.uuid));
        if linked || same(PackPlace::Development).next().is_some() {
            return ReviewStatus::AlreadyThereDevelopment;
        }
        let Some(old) = same(PackPlace::Global).max() else {
            return ReviewStatus::New;
        };
        if old >= manifest.version {
            return ReviewStatus::AlreadyThere;
        }
        let names = worlds
            .iter()
            .filter(|world| world.packs.iter().any(|pack| pack.uuid == manifest.uuid && pack.version == old))
            .map(|world| world.name.clone())
            .collect();
        ReviewStatus::Replaces { old, worlds: names }
    }

    // the manifest at `index`, with the name the pack's language files give it
    fn manifest<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        entries: &[(usize, PathBuf)],
        index: usize,
        prefix: &Path,
    ) -> Result<PackManifest, LauncherError> {
        let bytes = ZipGuard::read_entry(archive, index, Self::SMALL_LIMIT)?;
        let mut manifest = PackManifest::parse(&bytes)?;
        manifest.name = PackTexts::display_name(&manifest.name, |relative| {
            let wanted = prefix.join(relative);
            let (found, _) = entries.iter().find(|(_, path)| *path == wanted)?;
            ZipGuard::read_entry(archive, *found, Self::SMALL_LIMIT).ok()
        });
        Ok(manifest)
    }

    fn size_under<R: Read + Seek>(archive: &mut ZipArchive<R>, entries: &[(usize, PathBuf)], prefix: &Path) -> u64 {
        entries
            .iter()
            .filter(|(_, path)| path.starts_with(prefix))
            .filter_map(|(index, _)| archive.by_index_raw(*index).ok().map(|entry| entry.size()))
            .sum()
    }

    fn fallback_name(prefix: &Path, nested: Option<&Path>) -> String {
        let from = if prefix.as_os_str().is_empty() { nested.unwrap_or(prefix) } else { prefix };
        from.file_stem().map(|stem| stem.to_string_lossy().to_string()).unwrap_or_default()
    }

    fn refusal(path: &Path, ext: &str, error: LauncherError) -> FileReview {
        let reason = match error {
            LauncherError::BadArchive { reason, .. } if reason.starts_with("unpacks to more than") => {
                return FileReview::refuse(
                    path.to_path_buf(),
                    "There is not enough free space on the drive for this file.".to_string(),
                );
            }
            LauncherError::BadArchive { file, reason } if file.as_os_str().is_empty() => reason,
            LauncherError::BadArchive { file, reason } => format!("{} {reason}", file.display()),
            LauncherError::BadPackManifest(reason) => format!("its manifest.json cannot be read ({reason})"),
            LauncherError::NestedTooLarge { name, .. } => {
                return FileReview::refuse(
                    path.to_path_buf(),
                    format!(
                        "{name} in this add-on is larger than 512 MB. Unpack the add-on and import {name} on its own."
                    ),
                );
            }
            other => other.to_string(),
        };
        FileReview::refuse(path.to_path_buf(), format!("Not a valid .{ext}: {reason}."))
    }

    fn no_space(bytes: u64) -> String {
        format!(
            "There is not enough free space on the drive for this file: it needs {:.1} GB.",
            bytes as f64 / 1_000_000_000.0
        )
    }

    fn extension(path: &Path) -> Option<String> {
        path.extension().map(|ext| ext.to_string_lossy().to_lowercase())
    }
}
