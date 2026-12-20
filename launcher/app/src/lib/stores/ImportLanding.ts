import type { LauncherApi } from "#lib/api/LauncherApi.ts";
import type { DataTargetView } from "#lib/bindings/DataTargetView.ts";
import type { Navigate } from "./Navigate.ts";

export type ImportLandingApi = Pick<typeof LauncherApi, "instancesList">;

// Where the player lands after an import from Explorer or the Instances list: the page of an own folder's instance,
// or of the most recently played instance on shared data, on the tab of what was written. The `at` value makes the
// URL new even when that page is already open, so the page reads its lists again.
export class ImportLanding {
    private readonly api: ImportLandingApi;
    private readonly navigate: Navigate;
    private readonly clock: () => number;

    constructor(api: ImportLandingApi, navigate: Navigate, clock: () => number = Date.now) {
        this.api = api;
        this.navigate = navigate;
        this.clock = clock;
    }

    async land(target: DataTargetView, tab: "worlds" | "packs" | null): Promise<void> {
        const listed = await this.api.instancesList().catch(() => []);
        const on = listed.filter((item) => target.instances.includes(item.name));
        on.sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0));
        const first = on[0];
        if (first === undefined) {
            this.navigate("/instances");
            return;
        }
        const query = new URLSearchParams({ at: String(this.clock()) });
        if (tab !== null) query.set("tab", tab);
        this.navigate(`/instances/${encodeURIComponent(first.name)}?${query.toString()}`);
    }
}
