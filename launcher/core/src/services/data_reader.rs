use super::{LevelDatReader, PackTexts};
use crate::{PackEntry, PackKind, PackManifest, PackPlace, WorldEntry, WorldPackRef};
use serde_json::Value;
use std::path::{Path, PathBuf};

// Reads the worlds and packs of one `Minecraft Bedrock` folder. Nothing is written. A folder that cannot be read
// becomes a row that says so, never an error for the whole list.
pub struct DataReader;

impl Default for DataReader {
    fn default() -> Self {
        Self::new()
    }
}

impl DataReader {
    const USERS: &'static str = "Users";
    const SHARED: &'static str = "Shared";
    const WORLDS: &'static str = "minecraftWorlds";
    const MAX_DEPTH: u32 = 64;
    const MANIFEST: &'static str = "manifest.json";

    pub fn new() -> DataReader {
        DataReader
    }

    // every world under any `Users\<id>`, newest played first
    pub fn worlds(&self, bedrock: &Path) -> Vec<WorldEntry> {
        let packs = self.packs_without_counts(bedrock);
        let mut worlds: Vec<WorldEntry> = Vec::new();
        for folder in self.world_folders(bedrock) {
            worlds.push(self.world(&folder, &packs));
        }
        worlds.sort_by(|left, right| right.last_played.cmp(&left.last_played).then(left.id.cmp(&right.id)));
        worlds
    }

    // the global packs, then the development packs, then the packs inside each world
    pub fn packs(&self, bedrock: &Path) -> Vec<PackEntry> {
        let mut packs = self.packs_without_counts(bedrock);
        let refs: Vec<(PathBuf, Vec<(String, PackKind)>)> =
            self.world_folders(bedrock).into_iter().map(|folder| (folder.clone(), Self::listed(&folder))).collect();
        for pack in packs.iter_mut() {
            let Some(manifest) = &pack.manifest else {
                continue;
            };
            let in_scope = |folder: &PathBuf| match &pack.place {
                PackPlace::World(_) => pack.folder.starts_with(folder),
                _ => true,
            };
            pack.used_by = refs
                .iter()
                .filter(|(folder, listed)| in_scope(folder) && listed.iter().any(|(uuid, _)| *uuid == manifest.uuid))
                .count() as u32;
        }
        packs
    }

    // `Users\<id>\games\com.mojang` for every user folder, `Shared` included
    pub fn mojang_folders(&self, bedrock: &Path) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(bedrock.join(Self::USERS)) else {
            return Vec::new();
        };
        let mut found: Vec<PathBuf> = entries
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.path().join("games").join("com.mojang"))
            .filter(|path| path.is_dir())
            .collect();
        found.sort();
        found
    }

    pub fn shared_mojang(bedrock: &Path) -> PathBuf {
        bedrock.join(Self::USERS).join(Self::SHARED).join("games").join("com.mojang")
    }

    pub fn world_folders(&self, bedrock: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for mojang in self.mojang_folders(bedrock) {
            found.extend(Self::child_folders(&mojang.join(Self::WORLDS)));
        }
        found
    }

    fn packs_without_counts(&self, bedrock: &Path) -> Vec<PackEntry> {
        let mut packs = Vec::new();
        let shared = Self::shared_mojang(bedrock);
        for name in ["resource_packs", "behavior_packs"] {
            packs.extend(Self::read_packs(&shared.join(name), PackPlace::Global));
        }
        for mojang in self.mojang_folders(bedrock) {
            for name in ["development_resource_packs", "development_behavior_packs"] {
                packs.extend(Self::read_packs(&mojang.join(name), PackPlace::Development));
            }
        }
        for world in self.world_folders(bedrock) {
            let name = Self::world_name(&world);
            for sub in ["resource_packs", "behavior_packs"] {
                packs.extend(Self::read_packs(&world.join(sub), PackPlace::World(name.clone())));
            }
        }
        packs
    }

    fn world(&self, folder: &Path, packs: &[PackEntry]) -> WorldEntry {
        let id = folder.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
        let level = folder.join("level.dat");
        let readable = level.is_file();
        let last_played = std::fs::metadata(&level).and_then(|meta| meta.modified()).ok();
        let mut refs = Vec::new();
        for (file, kind) in
            [("world_resource_packs.json", PackKind::Resource), ("world_behavior_packs.json", PackKind::Behavior)]
        {
            for (uuid, version) in Self::listed_in(&folder.join(file)) {
                let place = Self::find(packs, &uuid, folder);
                refs.push(WorldPackRef { uuid, version, kind, place });
            }
        }
        WorldEntry {
            folder: folder.to_path_buf(),
            id,
            name: Self::world_name(folder),
            mode: if readable { LevelDatReader::game_mode(&level) } else { None },
            bytes: Self::size(folder, Self::MAX_DEPTH),
            last_played,
            packs: refs,
            readable,
        }
    }

    // A pack inside the world wins over a global pack, which wins over a development pack. The UUID decides; the
    // version a world lists may differ from the one on disk.
    fn find(packs: &[PackEntry], uuid: &str, world: &Path) -> Option<PackPlace> {
        let matches = |pack: &&PackEntry| pack.manifest.as_ref().is_some_and(|manifest| manifest.uuid == uuid);
        let inside = packs.iter().filter(matches).find(|pack| pack.folder.starts_with(world));
        let global = packs.iter().filter(matches).find(|pack| pack.place == PackPlace::Global);
        let development = packs.iter().filter(matches).find(|pack| pack.place == PackPlace::Development);
        inside.or(global).or(development).map(|pack| pack.place.clone())
    }

    fn listed(world: &Path) -> Vec<(String, PackKind)> {
        let mut all = Vec::new();
        for (file, kind) in
            [("world_resource_packs.json", PackKind::Resource), ("world_behavior_packs.json", PackKind::Behavior)]
        {
            all.extend(Self::listed_in(&world.join(file)).into_iter().map(|(uuid, _)| (uuid, kind)));
        }
        all
    }

    fn listed_in(file: &Path) -> Vec<(String, [u32; 3])> {
        let Ok(text) = std::fs::read_to_string(file) else {
            return Vec::new();
        };
        let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&text) else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(|item| {
                let uuid = item.get("pack_id")?.as_str()?.to_lowercase();
                let parts: Vec<u32> =
                    item.get("version")?.as_array()?.iter().filter_map(|n| n.as_u64().map(|n| n as u32)).collect();
                let mut version = [0u32; 3];
                for (slot, part) in version.iter_mut().zip(parts) {
                    *slot = part;
                }
                Some((uuid, version))
            })
            .collect()
    }

    // A folder without a `manifest.json` may hold its pack one folder down: the game's own import makes that layout
    // when a `.mcpack` has a top folder.
    fn read_packs(folder: &Path, place: PackPlace) -> Vec<PackEntry> {
        let mut packs = Vec::new();
        for outer in Self::child_folders(folder) {
            let inner: Vec<PathBuf> = if outer.join(Self::MANIFEST).is_file() {
                Vec::new()
            } else {
                Self::child_folders(&outer).into_iter().filter(|child| child.join(Self::MANIFEST).is_file()).collect()
            };
            let outer_linked = Self::is_link(&outer);
            let found = if inner.is_empty() { vec![outer] } else { inner };
            packs.extend(found.into_iter().map(|pack| PackEntry {
                manifest: Self::manifest(&pack),
                linked: outer_linked || Self::is_link(&pack),
                folder: pack,
                place: place.clone(),
                used_by: 0,
            }));
        }
        packs
    }

    // the pack's manifest, with the name its language files give it
    fn manifest(pack: &Path) -> Option<PackManifest> {
        let bytes = std::fs::read(pack.join(Self::MANIFEST)).ok()?;
        let mut manifest = PackManifest::parse(&bytes).ok()?;
        manifest.name = PackTexts::display_name(&manifest.name, |relative| std::fs::read(pack.join(relative)).ok());
        Some(manifest)
    }

    pub fn world_name(folder: &Path) -> String {
        let fallback = folder.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
        std::fs::read_to_string(folder.join("levelname.txt"))
            .ok()
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
            .unwrap_or(fallback)
    }

    fn is_link(path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
    }

    // child folders, junctions and symbolic links to folders included
    fn child_folders(folder: &Path) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return Vec::new();
        };
        let mut found: Vec<PathBuf> =
            entries.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
        found.sort();
        found
    }

    fn size(folder: &Path, depth: u32) -> u64 {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return 0;
        };
        let mut total = 0u64;
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth > 1 {
                total += Self::size(&entry.path(), depth - 1);
            } else if kind.is_file() {
                total += entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            }
        }
        total
    }
}
