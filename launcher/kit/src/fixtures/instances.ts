import type { GameVersion, Instance, ModCard, NewInstanceSummary } from "../model";

/** Content of artboards 03 and 04. */
export class InstanceFixtures {
    static readonly instances: Instance[] = [
        {
            id: "1.26.60.05",
            name: "1.26.60.05",
            swatch: 3,
            gameVersion: "1.26.60.5",
            ammlVersion: "26.60.5",
            modCount: 7,
            dataMode: "shared",
            folder: "%LOCALAPPDATA%\\amml\\instances\\1.26.60.05",
            activity: "last played 2 h ago",
            running: false,
            updateCount: 2,
        },
        {
            id: "1.26.60.05-scenes",
            name: "1.26.60.05-scenes",
            swatch: 5,
            gameVersion: "1.26.60.5",
            ammlVersion: "26.60.5",
            modCount: 5,
            dataMode: "shared",
            folder: "%LOCALAPPDATA%\\amml\\instances\\1.26.60.05-scenes",
            activity: "running since 14:02",
            running: true,
            updateCount: 1,
        },
        {
            id: "1.26.52.3-prores",
            name: "1.26.52.3-prores",
            swatch: 9,
            gameVersion: "1.26.52.3",
            ammlVersion: "26.52.1",
            modCount: 4,
            dataMode: "own",
            folder: "%LOCALAPPDATA%\\amml\\instances\\1.26.52.3-prores",
            activity: "last played 3 d ago",
            running: false,
            updateCount: 0,
        },
    ];

    static readonly versions: GameVersion[] = [
        { version: "1.26.60.5", channel: "release", state: "installed", size: 3_900_000_000, instanceCount: 2 },
        { version: "1.26.52.3", channel: "release", state: "installed", size: 3_700_000_000, instanceCount: 1 },
        { version: "1.26.51.1", channel: "release", state: "download", size: 4_100_000_000, instanceCount: 0 },
        { version: "1.26.50.2", channel: "release", state: "unsupported", instanceCount: 0 },
        { version: "1.26.41.1", channel: "release", state: "unsupported", instanceCount: 0 },
        { version: "1.26.70.20", channel: "preview", state: "download", size: 4_300_000_000, instanceCount: 0 },
        { version: "1.26.70.10", channel: "preview", state: "unsupported", instanceCount: 0 },
    ];

    static readonly summary: NewInstanceSummary = {
        ammlVersion: "26.60.5",
        defaultMods: 6,
        diskBytes: 1_900_000_000,
    };

    /** Name Paper shows in the new instance form. */
    static readonly draftName = "1.26.60.05-players";

    /** Version Paper shows selected in the new instance list. */
    static readonly selectedVersion = "1.26.60.5";

    /** Mods of the second step of the new instance flow: one locked core mod, seven defaults, one optional and one that needs a newer AMML. */
    static readonly newInstanceMods: ModCard[] = [
        { id: "@amml/modmanager", registryId: "amml", title: "Mod Manager", summary: "Installs, updates and removes mods from inside the game.", tags: [], version: "1.4.0", size: 420000, swatch: 1, state: "available", lockedNote: "Core, always installed" },
        { id: "@amml/zoom", registryId: "amml", title: "Zoom", summary: "Hold a key to zoom in on distant things.", tags: [], version: "1.2.0", size: 180000, swatch: 2, state: "available" },
        { id: "@amml/minimap", registryId: "amml", title: "Minimap", summary: "A small map in the corner of the screen.", tags: [], version: "2.1.0", size: 640000, swatch: 3, state: "available" },
        { id: "@kv/chunkborders", registryId: "amml", title: "Chunk Borders", summary: "Draws chunk edges and marks slime chunks.", tags: [], version: "1.1.2", size: 300000, swatch: 6, state: "available" },
        { id: "@tobi/clearweather", registryId: "amml", title: "Clear Weather", summary: "Turns rain and fog off on your screen only.", tags: [], version: "0.9.0", size: 200000, swatch: 8, state: "available" },
        { id: "@wayfarer/coordsplus", registryId: "amml", title: "Coords Plus", summary: "Copy coordinates, save waypoints and share them in chat.", tags: [], version: "1.7.0", size: 520000, swatch: 2, state: "available" },
        { id: "@logs/cuttree", registryId: "amml", title: "Cut Tree", summary: "Break one log, the whole tree comes down.", tags: [], version: "1.3.0", size: 150000, swatch: 7, state: "available" },
        { id: "@zed/cyanfilter", registryId: "amml", title: "Cyan Filter", summary: "Tints the screen for night builds.", tags: [], version: "1.0.2", size: 90000, swatch: 5, state: "available" },
        { id: "@amml/headless-input", registryId: "amml", title: "Headless Input", summary: "Drives the player from scripted input.", tags: [], version: "1.0.0", size: 340000, swatch: 4, state: "available", optional: true },
        {
            id: "@nova/customsky",
            registryId: "community",
            title: "Custom Sky",
            summary: "Swap the sky box per dimension.",
            tags: [],
            version: "2.0.0",
            size: 480_000,
            swatch: 3,
            state: "needsAmml",
            blockedNote: "Needs AMML 26.62.0",
        },
    ];
}
