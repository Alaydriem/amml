use super::{DataReader, FreeSpace, InstanceGuard, ZipGuard};
use crate::{
    ImportOutcome, ImportReview, ImportTab, ItemSource, LauncherError, LauncherPaths, PackKind, PackManifest,
    PackPlace, ReviewItem, ReviewStatus, ZipLimits,
};
use amml_gdk::ProcessInspector;
use std::fs::File;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use zip::ZipArchive;

// Writes a reviewed import. Each item is unpacked into a staging folder inside the target's `Minecraft Bedrock`
// folder and then renamed into place, so a failure or a cancel leaves no half pack and no half world. A replaced
// pack is moved aside and removed only after the new one is in place.
pub struct Importer<P: ProcessInspector> {
    guard: InstanceGuard<P>,
    paths: LauncherPaths,
    space: Arc<dyn FreeSpace>,
}

impl<P: ProcessInspector> Importer<P> {
    const STAGING: &'static str = ".amml-import-";
    // kept in the `Minecraft Bedrock` folder, where the game never reads packs
    const ASIDE: &'static str = ".amml-old-";
    // written into a moved-aside folder that could not be put back: it is the only copy, so the sweep keeps it
    const KEEP: &'static str = ".amml-restore";
    const NAME_LIMIT: usize = 64;
    const RESERVED: [&'static str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1",
        "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    const WORLD_ALPHABET: &'static [u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

    pub fn new(guard: InstanceGuard<P>, paths: LauncherPaths, space: Arc<dyn FreeSpace>) -> Importer<P> {
        Importer { guard, paths, space }
    }

    // `progress(done_bytes, total_bytes)` is called after each block written; `cancelled()` is asked after each block.
    pub fn apply(
        &self,
        review: &ImportReview,
        progress: &mut dyn FnMut(u64, u64),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<ImportOutcome, LauncherError> {
        let target = &review.target;
        self.ensure_stopped(review)?;
        let total = review.bytes();
        let free = self.space.free_bytes(&target.folder).unwrap_or(0);
        let limits = ZipLimits::import(free);
        if total > limits.max_unpacked {
            return Err(LauncherError::NoSpace { needed: total });
        }
        let bedrock = target.bedrock();
        std::fs::create_dir_all(&bedrock)?;
        Self::sweep(&bedrock);
        let mut done = 0u64;
        let mut on_block = |bytes: u64| {
            done += bytes;
            progress(done, total);
            !cancelled()
        };
        // Every item is unpacked first. A cancel or a failure before the last one is done leaves nothing in place.
        let mut staged: Vec<(&ReviewItem, PathBuf)> = Vec::new();
        for file in review.files.iter().filter(|file| file.refused.is_none()) {
            for item in &file.items {
                let source = match item {
                    ReviewItem::Pack { status, source, .. } if status.writes() => source,
                    ReviewItem::World { source, .. } => source,
                    ReviewItem::Pack { .. } => continue,
                };
                match self.stage(&file.file, source, &bedrock, &limits, &mut on_block) {
                    Ok(stage) => staged.push((item, stage)),
                    Err(error) => {
                        Self::drop_all(&staged);
                        return Err(error);
                    }
                }
            }
        }
        if let Err(error) = self.ensure_stopped(review) {
            Self::drop_all(&staged);
            return Err(error);
        }
        let mut outcome = ImportOutcome { packs: 0, worlds: 0, last: None };
        for (index, (item, stage)) in staged.iter().enumerate() {
            let placed = match item {
                ReviewItem::Pack { manifest, status, .. } => self.place_pack(&bedrock, manifest, status, stage),
                ReviewItem::World { .. } => self.place_world(&bedrock, stage),
            };
            if let Err(error) = placed {
                Self::drop_all(&staged[index + 1..]);
                return Err(error);
            }
            match item {
                ReviewItem::Pack { .. } => {
                    outcome.packs += 1;
                    outcome.last = Some(ImportTab::Packs);
                }
                ReviewItem::World { .. } => {
                    outcome.worlds += 1;
                    outcome.last = Some(ImportTab::Worlds);
                }
            }
        }
        Ok(outcome)
    }

    fn drop_all(staged: &[(&ReviewItem, PathBuf)]) {
        for (_, stage) in staged {
            let _ = std::fs::remove_dir_all(stage);
        }
    }

    // A game may start while a large world unpacks, so this runs again after unpacking, before anything is placed.
    fn ensure_stopped(&self, review: &ImportReview) -> Result<(), LauncherError> {
        for name in &review.target.instances {
            self.guard.ensure_stopped(&self.paths.instance(name), name)?;
        }
        Ok(())
    }

    // Staging and moved-aside folders left by a launcher that was killed mid-import. No import runs while this one starts: the job
    // runner holds one job at a time.
    fn sweep(bedrock: &Path) {
        let Ok(entries) = std::fs::read_dir(bedrock) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let keep = entry.path().join(Self::KEEP).exists();
            if (name.starts_with(Self::STAGING) || (name.starts_with(Self::ASIDE) && !keep))
                && entry.path().is_dir()
                && let Err(error) = std::fs::remove_dir_all(entry.path())
            {
                curia::warn!("an old import staging folder was not removed", {
                    folder: entry.path().display().to_string(),
                    error: error.to_string()
                });
            }
        }
    }

    // Unpacks one item into a new staging folder. On any error the staging folder is removed.
    fn stage(
        &self,
        file: &Path,
        source: &ItemSource,
        bedrock: &Path,
        limits: &ZipLimits,
        on_block: &mut dyn FnMut(u64) -> bool,
    ) -> Result<PathBuf, LauncherError> {
        let stage = bedrock.join(format!("{}{}", Self::STAGING, uuid::Uuid::new_v4().simple()));
        let result = Self::unpack(file, source, &stage, limits, on_block);
        if result.is_err() {
            let _ = std::fs::remove_dir_all(&stage);
        }
        result.map(|_| stage)
    }

    fn unpack(
        file: &Path,
        source: &ItemSource,
        stage: &Path,
        limits: &ZipLimits,
        on_block: &mut dyn FnMut(u64) -> bool,
    ) -> Result<(), LauncherError> {
        let bad = |reason: String| ZipGuard::bad(file.to_path_buf(), reason);
        let mut archive = ZipArchive::new(File::open(file)?).map_err(|error| bad(error.to_string()))?;
        let Some(nested) = &source.nested else {
            return Self::extract(&mut archive, &source.prefix, stage, limits, on_block);
        };
        let entries = ZipGuard::entries(&mut archive, limits)?;
        let Some((index, _)) = entries.iter().find(|(_, path)| path == nested) else {
            return Err(bad(format!("has no {}", nested.display())));
        };
        let bytes = ZipGuard::read_entry(&mut archive, *index, ZipLimits::NESTED)?;
        let mut inner = ZipArchive::new(Cursor::new(bytes)).map_err(|error| bad(error.to_string()))?;
        Self::extract(&mut inner, &source.prefix, stage, limits, on_block)
    }

    fn extract<R: Read + Seek>(
        archive: &mut ZipArchive<R>,
        prefix: &Path,
        stage: &Path,
        limits: &ZipLimits,
        on_block: &mut dyn FnMut(u64) -> bool,
    ) -> Result<(), LauncherError> {
        let entries = ZipGuard::entries(archive, limits)?;
        ZipGuard::extract_with(archive, &entries, prefix, stage, limits, on_block)
    }

    fn place_pack(
        &self,
        bedrock: &Path,
        manifest: &PackManifest,
        status: &ReviewStatus,
        stage: &Path,
    ) -> Result<(), LauncherError> {
        let result = match status {
            ReviewStatus::Replaces { .. } => match Self::installed_folder(bedrock, &manifest.uuid) {
                Some(old) => Self::swap(bedrock, &old, stage),
                None => Self::place_new(bedrock, manifest, stage),
            },
            _ => Self::place_new(bedrock, manifest, stage),
        };
        if result.is_err() {
            let _ = std::fs::remove_dir_all(stage);
        }
        result
    }

    fn place_new(bedrock: &Path, manifest: &PackManifest, stage: &Path) -> Result<(), LauncherError> {
        let folder = match manifest.kind {
            PackKind::Resource => "resource_packs",
            PackKind::Behavior => "behavior_packs",
        };
        let parent = DataReader::shared_mojang(bedrock).join(folder);
        std::fs::create_dir_all(&parent)?;
        let base = Self::safe_name(&manifest.name);
        let mut dest = parent.join(&base);
        let mut number = 2;
        while dest.exists() {
            dest = parent.join(format!("{base} ({number})"));
            number += 1;
        }
        std::fs::rename(stage, &dest)?;
        Ok(())
    }

    // The old folder is moved aside, the new one takes its name, and only then is the old one removed. When the
    // second rename fails the old folder is put back.
    fn swap(bedrock: &Path, old: &Path, stage: &Path) -> Result<(), LauncherError> {
        let aside = bedrock.join(format!("{}{}", Self::ASIDE, uuid::Uuid::new_v4().simple()));
        std::fs::rename(old, &aside)?;
        if let Err(error) = std::fs::rename(stage, old) {
            if std::fs::rename(&aside, old).is_err() {
                let _ = std::fs::write(aside.join(Self::KEEP), old.to_string_lossy().as_bytes());
                curia::error!("a replaced pack could not be put back", {
                    folder: aside.display().to_string(),
                    original: old.display().to_string()
                });
            }
            return Err(error.into());
        }
        if let Err(error) = std::fs::remove_dir_all(&aside) {
            curia::warn!("a replaced pack folder was not removed", {
                folder: aside.display().to_string(),
                error: error.to_string()
            });
        }
        Ok(())
    }

    fn installed_folder(bedrock: &Path, uuid: &str) -> Option<PathBuf> {
        DataReader::new()
            .packs(bedrock)
            .into_iter()
            .filter(|pack| pack.place == PackPlace::Global && !pack.linked)
            .filter_map(|pack| {
                pack.manifest
                    .as_ref()
                    .filter(|found| found.uuid == uuid)
                    .map(|found| (found.version, pack.folder.clone()))
            })
            .max_by(|left, right| left.0.cmp(&right.0))
            .map(|(_, folder)| folder)
    }

    fn place_world(&self, bedrock: &Path, stage: &Path) -> Result<(), LauncherError> {
        let parent = Self::world_parent(bedrock).join("minecraftWorlds");
        let result = std::fs::create_dir_all(&parent).and_then(|_| {
            let mut dest = parent.join(Self::world_folder_name());
            while dest.exists() {
                dest = parent.join(Self::world_folder_name());
            }
            std::fs::rename(stage, &dest)
        });
        if result.is_err() {
            let _ = std::fs::remove_dir_all(stage);
        }
        Ok(result?)
    }

    // the user folder with the most recently played world; `Users\Shared` when there is no other user folder
    fn world_parent(bedrock: &Path) -> PathBuf {
        let shared = DataReader::shared_mojang(bedrock);
        let reader = DataReader::new();
        let worlds = reader.world_folders(bedrock);
        reader
            .mojang_folders(bedrock)
            .into_iter()
            .filter(|mojang| *mojang != shared && Self::numeric_user(mojang))
            .map(|mojang| {
                let newest = worlds
                    .iter()
                    .filter(|world| world.starts_with(&mojang))
                    .filter_map(|world| {
                        std::fs::metadata(world.join("level.dat")).and_then(|meta| meta.modified()).ok()
                    })
                    .max();
                (newest, mojang)
            })
            .max_by(|left, right| left.0.cmp(&right.0))
            .map(|(_, mojang)| mojang)
            .unwrap_or(shared)
    }

    // `Users\<id>\games\com.mojang` where `<id>` is all digits (the game's user folders)
    fn numeric_user(mojang: &Path) -> bool {
        mojang
            .parent()
            .and_then(Path::parent)
            .and_then(Path::file_name)
            .is_some_and(|id| !id.is_empty() && id.to_string_lossy().chars().all(|c| c.is_ascii_digit()))
    }

    // 11 characters from a fresh UUID in a base64-like alphabet that Windows accepts, then `=`, like the game's names
    fn world_folder_name() -> String {
        let bytes = uuid::Uuid::new_v4().into_bytes();
        let mut name: String =
            bytes.iter().take(11).map(|byte| Self::WORLD_ALPHABET[(*byte & 0x3f) as usize] as char).collect();
        name.push('=');
        name
    }

    fn safe_name(name: &str) -> String {
        let mapped: String =
            name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
        let mut cleaned = mapped.trim_start().trim_end_matches([' ', '.']).to_string();
        if cleaned.chars().count() > Self::NAME_LIMIT {
            cleaned =
                cleaned.chars().take(Self::NAME_LIMIT).collect::<String>().trim_end_matches([' ', '.']).to_string();
        }
        if cleaned.is_empty() {
            return "pack".to_string();
        }
        let stem = cleaned.split('.').next().unwrap_or_default().trim_end().to_uppercase();
        if Self::RESERVED.contains(&stem.as_str()) {
            return format!("_{cleaned}");
        }
        cleaned
    }
}
