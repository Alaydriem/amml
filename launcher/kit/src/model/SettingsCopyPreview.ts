/** Why the settings of one source mod are not copied. */
export type NotCopiedReason = "notInTarget" | "notInNewInstanceList" | "failedToInstall";

/** One mod whose settings a copy replaces. `parts` is `config`, `data` or both. */
export interface SettingsCopyRow {
    id: string;
    name: string;
    parts: string[];
    bytes: number;
}

/** One source mod whose settings are not copied. `detail` is the install error of a mod that failed to install. */
export interface NotCopiedRow {
    id: string;
    name: string;
    reason: NotCopiedReason;
    detail?: string;
}

/** What a copy of mod settings from one instance into another would do. */
export interface SettingsCopyPreview {
    copied: SettingsCopyRow[];
    notCopied: NotCopiedRow[];
}
