import type { ImportItem, ImportReview, ImportTarget } from "../model";

/** The reviews of artboards 06j, 06k, 06n, 06o and 06p. */
export class ImportFixtures {
    static readonly toolsNew: ImportItem = {
        world: false,
        name: "Better Tools",
        version: "2.4.0",
        kind: "resource",
        status: "new",
        worlds: [],
        nameTaken: false,
    };

    static readonly toolsReplaces: ImportItem = {
        world: false,
        name: "Better Tools",
        version: "2.4.0",
        kind: "behavior",
        status: "replaces",
        oldVersion: "2.3.1",
        worlds: ["Trident Killer", "Skyblock Classic", "Redstone Lab"],
        nameTaken: false,
    };

    static readonly skyblock: ImportItem = {
        world: true,
        name: "Skyblock Classic",
        status: "new-world",
        worlds: [],
        size: "38 MB",
        mode: "survival",
        nameTaken: false,
    };

    static readonly addon: ImportReview = {
        target: "1.26.60.05",
        shared: true,
        folder: "%LOCALAPPDATA%\\amml\\data",
        others: ["1.26.60.05-scenes"],
        files: [{ name: "better-tools-2.4.mcaddon", items: [ImportFixtures.toolsNew, ImportFixtures.toolsReplaces] }],
        packs: 2,
        worlds: 0,
    };

    static readonly ownWorld: ImportReview = {
        target: "1.26.62.01-test",
        shared: false,
        folder: "%LOCALAPPDATA%\\amml\\instances\\1.26.62.01-test",
        others: [],
        files: [
            {
                name: "skyblock-classic.mcworld",
                items: [
                    { ...ImportFixtures.skyblock, nameTaken: true },
                    { world: false, name: "Skyblock Rules", version: "3.1.0", kind: "behavior", status: "stays-in-world", worlds: [], nameTaken: false },
                ],
            },
        ],
        packs: 0,
        worlds: 1,
    };

    static readonly several: ImportReview = {
        target: "1.26.52.3-prores",
        shared: false,
        folder: "%LOCALAPPDATA%\\amml\\instances\\1.26.52.3-prores",
        others: [],
        files: [
            { name: "better-tools-2.4.mcaddon", items: [ImportFixtures.toolsNew, { ...ImportFixtures.toolsNew, kind: "behavior" }] },
            { name: "skyblock-classic.mcworld", items: [ImportFixtures.skyblock] },
            { name: "shaders-old.mcpack", items: [], refused: "Not a valid .mcpack: there is no manifest.json in it." },
        ],
        packs: 2,
        worlds: 1,
    };

    static readonly running: ImportReview = { ...ImportFixtures.addon, running: "1.26.60.05-scenes" };

    static readonly invalid: ImportReview = {
        ...ImportFixtures.addon,
        files: [
            {
                name: "realistic-water.mcpack",
                items: [],
                refused: "Not a valid .mcpack: there is no manifest.json in it, so the game could not load it either. Nothing was written.",
            },
        ],
        packs: 0,
        worlds: 0,
    };

    static readonly targets: ImportTarget[] = [
        {
            id: "shared",
            label: "Shared data",
            shared: true,
            folder: "%LOCALAPPDATA%\\amml\\data",
            instances: ["1.26.60.05", "1.26.60.05-scenes"],
            running: ["1.26.60.05-scenes"],
        },
        {
            id: "1.26.52.3-prores",
            label: "1.26.52.3-prores",
            shared: false,
            folder: "%LOCALAPPDATA%\\amml\\instances\\1.26.52.3-prores",
            instances: ["1.26.52.3-prores"],
            running: [],
        },
    ];
}
