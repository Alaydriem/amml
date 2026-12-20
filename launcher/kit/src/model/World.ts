/** What a pack changes: the look (resource) or the behaviour (behavior). */
export type PackKind = "resource" | "behavior";

/** Where a pack a world lists was found; `missing` when no pack with that UUID is in the data folder. */
export type WorldPackWhere = "global" | "development" | "world" | "missing";

/** A pack one world lists. */
export interface WorldPack {
    kind: PackKind;
    name: string;
    version: string;
    where: WorldPackWhere;
}

/** One world of an instance's data folder. Sizes and times come formatted from the app. */
export interface World {
    /** The world's folder name. */
    id: string;
    name: string;
    mode?: string;
    size: string;
    lastPlayed?: string;
    /** False when the folder has no `level.dat`: the row says it could not be read. */
    readable: boolean;
    packs: WorldPack[];
}
