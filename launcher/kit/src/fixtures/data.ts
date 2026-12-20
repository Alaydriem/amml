import type { Pack, World } from "../model";

/** The worlds and packs of artboards 06h and 06i. */
export class DataFixtures {
    static readonly worlds: World[] = [
        {
            id: "0a7TZUcIAgA=",
            name: "Trident Killer",
            mode: "survival",
            size: "412 MB",
            lastPlayed: "2 h ago",
            readable: true,
            packs: [
                { kind: "resource", name: "Faithful 32x", version: "1.21.0", where: "global" },
                { kind: "resource", name: "Trident Killer RP", version: "1.0.3", where: "world" },
                { kind: "behavior", name: "Trident Killer BP", version: "1.0.3", where: "world" },
            ],
        },
        {
            id: "Kp2mQ0vRAQA=",
            name: "Skyblock Classic",
            mode: "survival",
            size: "38 MB",
            lastPlayed: "yesterday",
            readable: true,
            packs: [
                { kind: "resource", name: "Better Tools", version: "2.4.0", where: "global" },
                { kind: "behavior", name: "Skyblock Rules", version: "3.1.0", where: "world" },
            ],
        },
        { id: "zV1cY8sBAwA=", name: "Creative Flat", mode: "creative", size: "6 MB", lastPlayed: "3 Nov", readable: true, packs: [] },
        {
            id: "Ht9xLm2qBQA=",
            name: "Redstone Lab",
            mode: "creative",
            size: "91 MB",
            lastPlayed: "28 Oct",
            readable: true,
            packs: [
                { kind: "behavior", name: "Redstone Tools", version: "1.2.0", where: "missing" },
                { kind: "behavior", name: "Wip Circuits", version: "0.1.0", where: "development" },
            ],
        },
    ];

    static readonly broken: World = { id: "brokenWorld=", name: "brokenWorld=", size: "0 B", readable: false, packs: [] };

    static readonly packs: Pack[] = [
        { id: "g/faithful", name: "Faithful 32x", kind: "resource", version: "1.21.0", where: "global", usedBy: 2, readable: true },
        { id: "g/tools-rp", name: "Better Tools", kind: "resource", version: "2.4.0", where: "global", usedBy: 1, readable: true },
        { id: "g/tools-bp", name: "Better Tools", kind: "behavior", version: "2.4.0", where: "global", usedBy: 1, readable: true },
        { id: "d/wip", name: "Wip Circuits", kind: "behavior", version: "0.1.0", where: "development", usedBy: 1, readable: true },
        { id: "w/tk-rp", name: "Trident Killer RP", kind: "resource", version: "1.0.3", where: "world", worldName: "Trident Killer", usedBy: 1, readable: true },
        { id: "w/sky-bp", name: "Skyblock Rules", kind: "behavior", version: "3.1.0", where: "world", worldName: "Skyblock Classic", usedBy: 1, readable: true },
        { id: "g/broken", name: "broken-pack", where: "global", usedBy: 0, readable: false },
    ];
}
