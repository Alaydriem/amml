import { describe, expect, it, vi } from "vitest";
import type { JobSnapshot } from "#lib/bindings/JobSnapshot.ts";
import { ExportStore, type ExportApi } from "#lib/stores/ExportStore.svelte.ts";

function api(overrides: Partial<ExportApi> = {}): ExportApi {
    return {
        exportDefault: vi.fn(async () => ({ fileName: "Tree Farm.mcworld", folder: "C:\\Users\\me\\Downloads", extension: "mcworld", name: "Tree Farm", bytes: 1000 })),
        exportPickPath: vi.fn(async () => "C:\\Users\\me\\Downloads\\Tree Farm.mcworld"),
        exportStart: vi.fn(async () => 5),
        openPath: vi.fn(async () => {}),
        ...overrides,
    };
}

const done = { id: 5, state: "done" } as unknown as JobSnapshot;

describe("ExportStore", () => {
    it("export cancelled in the dialog starts nothing", async () => {
        const calls = api({ exportPickPath: vi.fn(async () => null) });
        const store = new ExportStore(calls, vi.fn(), vi.fn(async () => done), () => "/instances/play");

        await store.export("play", "C:\\w\\tree");

        expect(calls.exportStart).not.toHaveBeenCalled();
        expect(store.notice).toBeNull();
    });

    it("a small export shows the notice and opens the folder of the file", async () => {
        const calls = api();
        const store = new ExportStore(calls, vi.fn(), vi.fn(async () => done), () => "/instances/play");

        await store.export("play", "C:\\w\\tree");
        await store.showFolder();

        expect(calls.exportPickPath).toHaveBeenCalledWith("Tree Farm.mcworld", "C:\\Users\\me\\Downloads", "mcworld");
        expect(calls.exportStart).toHaveBeenCalledWith("play", "C:\\w\\tree", "C:\\Users\\me\\Downloads\\Tree Farm.mcworld");
        expect(store.notice).toEqual({ file: "Tree Farm.mcworld", folder: "Downloads" });
        expect(calls.openPath).toHaveBeenCalledWith("C:\\Users\\me\\Downloads");
    });

    it("a large export goes to the progress page and comes back", async () => {
        const navigate = vi.fn();
        const watch = vi.fn(async () => done);
        const big = vi.fn(async () => ({ fileName: "p.mcpack", folder: "C:\\d", extension: "mcpack", name: "p", bytes: 300 * 1024 * 1024 }));
        const store = new ExportStore(api({ exportDefault: big }), navigate, watch, () => "/instances/play?tab=worlds");

        await store.export("play", "C:\\packs\\pbr");

        expect(navigate).toHaveBeenCalledWith(`/instances/install?return=${encodeURIComponent("/instances/play?tab=worlds")}`);
        expect(watch).not.toHaveBeenCalled();
    });

    it("a refused export shows its fault", async () => {
        const fault = { kind: "instance-running", code: null, values: { name: "play" }, restored: true };
        const failed = { id: 5, state: "failed", fault } as unknown as JobSnapshot;
        const store = new ExportStore(api(), vi.fn(), vi.fn(async () => failed), () => "/instances/play");

        await store.export("play", "C:\\w\\tree");

        expect(store.fault).toEqual(fault);
        expect(store.notice).toBeNull();
    });

    it("a world refused before the dialog opens no dialog", async () => {
        const refused = vi.fn(async () => {
            throw { kind: "instance-running", code: null, values: { name: "play" }, restored: true };
        });
        const calls = api({ exportDefault: refused });
        const store = new ExportStore(calls, vi.fn(), vi.fn(async () => done), () => "/instances/play");

        await store.export("play", "C:\\w\\tree");

        expect(calls.exportPickPath).not.toHaveBeenCalled();
        expect(store.fault).not.toBeNull();
    });
});

