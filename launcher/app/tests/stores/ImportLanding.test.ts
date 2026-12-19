import { describe, expect, it, vi } from "vitest";
import type { DataTargetView } from "#lib/bindings/DataTargetView.ts";
import { ImportLanding } from "#lib/stores/ImportLanding.ts";
import { Samples } from "../support/Samples.ts";

const shared: DataTargetView = { id: "shared", folder: "C:\\amml\\data", shared: true, instances: ["old", "new"], running: [] };

describe("ImportLanding", () => {
    it("opens the most recently played instance of the target on the tab of what was written", async () => {
        const navigate = vi.fn();
        const api = {
            instancesList: vi.fn(async () => [
                Samples.instance("old", { lastPlayed: 10 }),
                Samples.instance("new", { lastPlayed: 20 }),
                Samples.instance("other", { lastPlayed: 99 }),
            ]),
        };

        await new ImportLanding(api, navigate, () => 7).land(shared, "packs");

        expect(navigate).toHaveBeenCalledExactlyOnceWith("/instances/new?at=7&tab=packs");
    });

    it("a new value each time, so an open page reads its lists again", async () => {
        const navigate = vi.fn();
        let now = 1;
        const api = { instancesList: vi.fn(async () => [Samples.instance("new")]) };
        const landing = new ImportLanding(api, navigate, () => now++);

        await landing.land(shared, "worlds");
        await landing.land(shared, "worlds");

        expect(navigate.mock.calls[0]?.[0]).not.toBe(navigate.mock.calls[1]?.[0]);
    });

    it("goes to the list when no instance uses the target", async () => {
        const navigate = vi.fn();
        await new ImportLanding({ instancesList: vi.fn(async () => []) }, navigate).land(shared, "worlds");

        expect(navigate).toHaveBeenCalledExactlyOnceWith("/instances");
    });
});
