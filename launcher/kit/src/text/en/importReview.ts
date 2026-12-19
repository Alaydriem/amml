import type { ChooseTargetDialogText } from "../../components/import/ChooseTargetDialog";
import type { DropZoneText } from "../../components/import/DropZone";
import type { ImportReviewDialogText } from "../../components/import/ImportReviewDialog";

export const importReviewEn: ImportReviewDialogText = {
    eyebrow: "Import into {target}",
    sharedTag: " · shared data",
    ownTag: " · own data",
    filesTitle: "{count} files",
    inThisFile: "In this file · {summary}",
    counts: { pack: "1 pack", packs: "{count} packs", world: "1 world", worlds: "{count} worlds" },
    importLabel: "Import {what}",
    importWorld: "Import world",
    and: "and",
    skipped: "skipped",
    shared: "**Shared data.** These go into {folder}, so {others} get them too. No world changes: turn packs on for a world in the game.",
    sharedAlone: "**Shared data.** These go into {folder}. No world changes: turn packs on for a world in the game.",
    own: "**Own data.** These go into this instance's own folder only. No other instance sees them.",
    running: "**{name} is running.** It uses the same data folder, so nothing can be written now. Close the game and this dialog updates by itself.",
    cancel: "Cancel",
    close: "Close",
    back: "Back",
    row: {
        kinds: { resource: "Resource", behavior: "Behavior", world: "World" },
        status: {
            new: "new",
            "already-there": "already there",
            "already-there-development": "already there (development)",
            "stays-in-world": "stays in the world",
            "new-world": "new world",
        },
        replaces: "replaces {version}",
        worldDetail: "{size} · {mode}",
        beside: "added beside",
        worldsLabel: "{count} worlds",
        worldLabel: "1 world",
        worldsBody: "{names} use {name} {version}.",
        worldBody: "{names} uses {name} {version}.",
        andMore: "and {count} more",
        worldsAfter: "They will use the new version.",
    },
};

/** The drop zone of an instance page: the target is that instance's folder. */
export const dropZoneEn: DropZoneText = {
    title: "Drop to import",
    hint: "Only .mcworld, .mcaddon and .mcpack files can be imported.",
    release: "Release to import · {count} files",
    releaseOne: "Release to import · 1 file",
    into: "Into {target}",
    kinds: { world: "World", pack: "Pack", addon: "Add-on" },
    tabs: { world: "Worlds tab", pack: "Packs tab", addon: "Packs tab" },
    nothingYet: "Nothing is written yet. You see what is inside first.",
};

/** The drop zone of the Instances list: the folder is chosen next. */
export const dropZoneListEn: DropZoneText = {
    title: "Drop to import",
    hint: ".mcworld · .mcaddon · .mcpack — you choose the data folder next",
};

export const chooseTargetEn: ChooseTargetDialogText = {
    eyebrow: "Opened from Explorer · {count} files",
    title: "Where should these go?",
    folderLabel: "Data folder",
    ownTag: "Own data",
    running: "(running)",
    note: "**Pick a data folder.** Every instance on that folder sees what you import. The next step shows what is in each file. Nothing is written until you confirm.",
    cancel: "Cancel",
    next: "Continue",
};

/** The Instances list while files are dragged over it. */
export const dropOnListEn = {
    choose: "Drop on an instance to import into its data, or drop here to choose where.",
    here: "Release to import here",
    shared: "Release to import into shared data",
    ownDetail: "Own data folder · only this instance",
    sharedDetail: "Every instance on shared data gets it",
};

/** The notice after a small export. */
export const exportNoticeEn = {
    body: "Exported **{file}** to {folder}",
    showInFolder: "Show in folder",
};
