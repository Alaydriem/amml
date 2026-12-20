import type { PackKind } from "./World";

/** Where a pack folder lives: the global packs, the development packs, or inside a world. */
export type PackWhere = "global" | "development" | "world";

/** One pack folder of an instance's data folder. */
export interface Pack {
    /** The pack's folder path; unique in a list. */
    id: string;
    /** The manifest name, or the folder name when the manifest cannot be read. */
    name: string;
    kind?: PackKind;
    version?: string;
    where: PackWhere;
    /** The world a pack inside a world belongs to. */
    worldName?: string;
    usedBy: number;
    readable: boolean;
}
