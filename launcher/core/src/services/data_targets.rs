use super::PathKey;
use crate::{DataTarget, InstanceState, LauncherPaths, LauncherSettings};
use std::collections::BTreeMap;

// Groups instances by the data folder they really use. The shared data folder is always a target and comes first.
pub struct DataTargets {
    paths: LauncherPaths,
}

impl DataTargets {
    pub fn new(paths: LauncherPaths) -> DataTargets {
        DataTargets { paths }
    }

    pub fn list(&self, settings: &LauncherSettings, states: &[InstanceState]) -> Vec<DataTarget> {
        let shared_folder = settings.data_dir(&self.paths);
        let shared_key = PathKey::of(&shared_folder);
        let mut shared = DataTarget {
            id: DataTarget::SHARED_ID.to_string(),
            folder: shared_folder.clone(),
            shared: true,
            instances: Vec::new(),
        };
        let mut others: BTreeMap<String, DataTarget> = BTreeMap::new();
        let mut sorted: Vec<&InstanceState> = states.iter().collect();
        sorted.sort_by(|left, right| left.name.cmp(&right.name));
        for state in sorted {
            let folder = state.data_dir.clone().unwrap_or_else(|| shared_folder.clone());
            let key = PathKey::of(&folder);
            if key == shared_key {
                shared.instances.push(state.name.clone());
                continue;
            }
            let entry = others.entry(key).or_insert_with(|| DataTarget {
                id: DataTarget::own_id(&state.name),
                folder,
                shared: false,
                instances: Vec::new(),
            });
            entry.instances.push(state.name.clone());
        }
        let mut rest: Vec<DataTarget> = others.into_values().collect();
        rest.sort_by(|left, right| left.id.cmp(&right.id));
        let mut targets = vec![shared];
        targets.extend(rest);
        targets
    }

    pub fn for_instance(
        &self,
        settings: &LauncherSettings,
        states: &[InstanceState],
        name: &str,
    ) -> Option<DataTarget> {
        self.list(settings, states).into_iter().find(|target| target.instances.iter().any(|item| item == name))
    }
}
