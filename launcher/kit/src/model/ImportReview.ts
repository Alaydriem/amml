import type { PackKind } from "./World";

/** What an import does with one item of a file. */
export type ImportItemStatus =
    | "new"
    | "replaces"
    | "already-there"
    | "already-there-development"
    | "stays-in-world"
    | "new-world";

/** One pack or world found in an import file. */
export interface ImportItem {
    world: boolean;
    name: string;
    version?: string;
    kind?: PackKind;
    status: ImportItemStatus;
    /** The installed version a `replaces` pack takes the place of. */
    oldVersion?: string;
    /** For `replaces`: the worlds that list the old version. */
    worlds: string[];
    /** A world's size, formatted by the app. */
    size?: string;
    mode?: string;
    /** A world with the same name is already in the data folder: the new one goes beside it. */
    nameTaken: boolean;
}

/** One import file and what it holds, or why it is refused. */
export interface ImportFile {
    name: string;
    items: ImportItem[];
    refused?: string;
}

/** What an import into one data folder would write. */
export interface ImportReview {
    /** "Shared data" or an instance name. */
    target: string;
    shared: boolean;
    folder: string;
    /** The other instances on a shared folder, which get the import too. */
    others: string[];
    /** An instance on the target whose game runs now; nothing can be written. */
    running?: string;
    files: ImportFile[];
    packs: number;
    worlds: number;
}
