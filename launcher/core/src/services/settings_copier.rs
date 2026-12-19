use crate::{CoreProgress, InstanceState, LauncherError, ModId, NotCopiedReason, SettingsCopyPlan, SettingsCopyRow};
use amml_gdk::TreeOps;
use std::path::PathBuf;

// Copies the `config` and `data` folders of each mod from one instance into the same mod of another. The target's
// folders move aside first and come back when the copy fails, so the target is never left half changed.
pub struct SettingsCopier;

impl SettingsCopier {
    const PARTS: [&'static str; 2] = ["config", "data"];

    // Matches the mods by id. A source mod the target lacks gets the reason `missing` gives for it.
    pub fn plan(
        source: &InstanceState,
        target: &InstanceState,
        missing: impl Fn(&ModId) -> NotCopiedReason,
    ) -> SettingsCopyPlan {
        let mut plan = SettingsCopyPlan::default();
        for found in &source.mods {
            let parts: Vec<&'static str> =
                Self::PARTS.into_iter().filter(|part| found.folder.join(part).is_dir()).collect();
            if parts.is_empty() {
                continue;
            }
            match target.mods.iter().find(|installed| installed.id == found.id) {
                Some(installed) => {
                    let bytes = parts
                        .iter()
                        .map(|part| TreeOps::stats(&found.folder.join(part)).map(|(_, bytes)| bytes).unwrap_or(0))
                        .sum();
                    plan.copied.push(SettingsCopyRow {
                        id: found.id.clone(),
                        from: found.folder.clone(),
                        to: installed.folder.clone(),
                        parts,
                        bytes,
                    });
                }
                None => plan.not_copied.push((found.id.clone(), missing(&found.id))),
            }
        }
        plan
    }

    pub fn copy(plan: &SettingsCopyPlan, progress: &mut impl FnMut(CoreProgress)) -> Result<(), LauncherError> {
        // each part placed so far, with the folder it replaced
        let mut placed: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
        match Self::copy_rows(plan, progress, &mut placed) {
            Ok(()) => {
                for aside in placed.iter().filter_map(|(_, aside)| aside.as_ref()) {
                    if let Err(error) = TreeOps::remove(aside) {
                        curia::warn!("an old settings folder was not deleted", {
                            folder: aside.display().to_string(),
                            error: error.to_string(),
                        });
                    }
                }
                Ok(())
            }
            Err(error) => {
                Self::undo(&placed);
                Err(error)
            }
        }
    }

    fn copy_rows(
        plan: &SettingsCopyPlan,
        progress: &mut impl FnMut(CoreProgress),
        placed: &mut Vec<(PathBuf, Option<PathBuf>)>,
    ) -> Result<(), LauncherError> {
        for row in &plan.copied {
            progress(CoreProgress::CopyingSettings { id: row.id.as_str() });
            for part in &row.parts {
                let target = row.to.join(part);
                let aside = if target.exists() {
                    let aside = row.to.join(format!(".{part}-old-{}", uuid::Uuid::new_v4().simple()));
                    std::fs::rename(&target, &aside)?;
                    Some(aside)
                } else {
                    None
                };
                // recorded before the copy, so a copy that fails halfway is removed as well
                placed.push((target.clone(), aside));
                TreeOps::copy(&row.from.join(part), &target, &[])?;
            }
        }
        Ok(())
    }

    fn undo(placed: &[(PathBuf, Option<PathBuf>)]) {
        for (target, aside) in placed.iter().rev() {
            if let Err(error) = TreeOps::remove(target) {
                curia::warn!("a copied settings folder was not removed", {
                    folder: target.display().to_string(),
                    error: error.to_string(),
                });
                continue;
            }
            if let Some(aside) = aside
                && let Err(error) = std::fs::rename(aside, target)
            {
                curia::warn!("an old settings folder was not put back", {
                    folder: aside.display().to_string(),
                    error: error.to_string(),
                });
            }
        }
    }
}
