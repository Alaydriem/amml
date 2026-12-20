import type { LauncherApi } from "#lib/api/LauncherApi.ts";
import type { ImportStore } from "./ImportStore.svelte.ts";
import type { Navigate } from "./Navigate.ts";

export type ExplorerImportApi = Pick<typeof LauncherApi, "importInboxTake" | "setupGet">;

// Files from Explorer and from a drop on the Instances list. They wait in the launcher's inbox until the first run
// is done, then open "Choose where" over the Instances list.
export class ExplorerImport {
    private readonly api: ExplorerImportApi;
    private readonly importer: ImportStore;
    private readonly navigate: Navigate;

    constructor(api: ExplorerImportApi, importer: ImportStore, navigate: Navigate) {
        this.api = api;
        this.importer = importer;
        this.navigate = navigate;
    }

    // Called at start, when the launcher says files arrived, and after each page change (the first run ending is one).
    async check(): Promise<void> {
        let setup;
        try {
            setup = await this.api.setupGet();
        } catch {
            return;
        }
        if (setup.needed) return;
        const paths = await this.api.importInboxTake();
        await this.open(paths, "explorer");
    }

    // A drop on the Instances list goes to the same "Choose where" step, or, dropped on a row, straight to the review
    // for that row's data target.
    async open(paths: readonly string[], origin: "explorer" | "drop" = "drop", target: string | null = null): Promise<void> {
        if (paths.length === 0) return;
        if (this.importer.step === null && target === null) this.navigate("/instances");
        await this.importer.open(paths, target, origin);
    }
}
