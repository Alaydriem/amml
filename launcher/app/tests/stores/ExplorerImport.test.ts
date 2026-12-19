import { describe, expect, it, vi } from "vitest";
import type { DataTargetView } from "#lib/bindings/DataTargetView.ts";
import type { SetupView } from "#lib/bindings/SetupView.ts";
import { ExplorerImport, type ExplorerImportApi } from "#lib/stores/ExplorerImport.ts";
import { ImportStore } from "#lib/stores/ImportStore.svelte.ts";

const shared: DataTargetView = { id: "shared", folder: "C:\\amml\\data", shared: true, instances: ["play"], running: [] };
const own: DataTargetView = { id: "solo", folder: "C:\\amml\\instances\\solo", shared: false, instances: ["solo"], running: [] };

function importer(): ImportStore {
    return new ImportStore(
        {
            dataTargets: vi.fn(async () => [shared, own]),
            importReview: vi.fn(async () => {
                throw new Error("not in this test");
            }),
            importStart: vi.fn(async () => 1),
        },
        vi.fn(),
        vi.fn(),
    );
}

function api(needed: () => boolean, paths: string[]): ExplorerImportApi {
    return {
        setupGet: vi.fn(async () => ({ needed: needed() }) as unknown as SetupView),
        importInboxTake: vi.fn(async () => paths.splice(0)),
    };
}

describe("ExplorerImport", () => {
    it("files held until first run ends", async () => {
        let firstRun = true;
        const calls = api(() => firstRun, ["C:\\in\\a.mcpack"]);
        const store = importer();
        const navigate = vi.fn();
        const flow = new ExplorerImport(calls, store, navigate);

        await flow.check();
        expect(calls.importInboxTake).not.toHaveBeenCalled();
        expect(store.step).toBeNull();

        firstRun = false;
        await flow.check();

        expect(navigate).toHaveBeenCalledWith("/instances");
        expect(store.step).toBe("choose");
        expect(store.files).toEqual(["C:\\in\\a.mcpack"]);
        expect(store.target).toBeNull();
    });

    it("an empty inbox changes nothing", async () => {
        const store = importer();
        const navigate = vi.fn();
        await new ExplorerImport(api(() => false, []), store, navigate).check();

        expect(navigate).not.toHaveBeenCalled();
        expect(store.step).toBeNull();
    });
});
