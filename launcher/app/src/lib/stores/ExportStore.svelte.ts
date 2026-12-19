import { ApiFault } from "#lib/api/ApiFault.ts";
import type { LauncherApi } from "#lib/api/LauncherApi.ts";
import type { FaultView } from "#lib/bindings/FaultView.ts";
import type { JobSnapshot } from "#lib/bindings/JobSnapshot.ts";
import { ImportPresenter } from "#lib/present/ImportPresenter.ts";
import type { Navigate } from "./Navigate.ts";

export type ExportApi = Pick<typeof LauncherApi, "exportDefault" | "exportPickPath" | "exportStart" | "openPath">;

// One export of a world or pack folder: the save dialog, then the job. A large export shows the progress page and
// comes back to the instance page; a small one ends with a notice that can open the folder of the file.
export class ExportStore {
    // above this many bytes the export shows the progress page
    static readonly LARGE = 200 * 1024 * 1024;
    // how long the notice after a small export stays
    static readonly NOTICE_MILLIS = 5000;

    // the file name and folder name of the last small export, while its notice shows
    notice = $state<{ file: string; folder: string } | null>(null);
    fault = $state<FaultView | null>(null);
    // the file the last export wrote, for "Show in folder"
    file = $state<string | null>(null);
    private noticeTimer: ReturnType<typeof setTimeout> | undefined;

    private readonly api: ExportApi;
    private readonly navigate: Navigate;
    private readonly watch: (id: number) => Promise<JobSnapshot>;
    // the instance page to come back to from the progress page
    private readonly here: () => string;

    constructor(api: ExportApi, navigate: Navigate, watch: (id: number) => Promise<JobSnapshot>, here: () => string) {
        this.api = api;
        this.navigate = navigate;
        this.watch = watch;
        this.here = here;
    }

    async export(instance: string, folder: string): Promise<void> {
        this.fault = null;
        try {
            const start = await this.api.exportDefault(instance, folder);
            const dest = await this.api.exportPickPath(start.fileName, start.folder, start.extension);
            if (dest === null) return;
            const id = await this.api.exportStart(instance, folder, dest);
            if (start.bytes > ExportStore.LARGE) {
                this.navigate(`/instances/install?return=${encodeURIComponent(this.here())}`);
                return;
            }
            const snapshot = await this.watch(id);
            if (snapshot.state === "failed") {
                this.fault = snapshot.fault;
                return;
            }
            if (snapshot.state !== "done") return;
            this.file = dest;
            this.show({ file: ImportPresenter.fileName(dest), folder: ImportPresenter.fileName(ExportStore.parent(dest)) });
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
    }

    async showFolder(): Promise<void> {
        if (this.file === null) return;
        try {
            await this.api.openPath(ExportStore.parent(this.file));
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
    }

    dismiss(): void {
        clearTimeout(this.noticeTimer);
        this.notice = null;
        this.fault = null;
    }

    static parent(path: string): string {
        const at = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
        return at > 0 ? path.slice(0, at) : path;
    }

    private show(notice: { file: string; folder: string }): void {
        clearTimeout(this.noticeTimer);
        this.notice = notice;
        this.noticeTimer = setTimeout(() => (this.notice = null), ExportStore.NOTICE_MILLIS);
    }
}
