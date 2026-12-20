import { ApiFault } from "#lib/api/ApiFault.ts";
import type { LauncherApi } from "#lib/api/LauncherApi.ts";
import type { DataTargetView } from "#lib/bindings/DataTargetView.ts";
import type { FaultView } from "#lib/bindings/FaultView.ts";
import type { ImportReviewView } from "#lib/bindings/ImportReviewView.ts";
import type { JobSnapshot } from "#lib/bindings/JobSnapshot.ts";
import { ImportPresenter } from "#lib/present/ImportPresenter.ts";
import { ImportTextSet } from "#lib/text/ImportTextSet.ts";
import type { Navigate } from "./Navigate.ts";

export type ImportApi = Pick<typeof LauncherApi, "dataTargets" | "importReview" | "importStart">;

// One import: the files, the "Choose where" step when no target is given, the review, and the job. Files that
// arrive while a step is open join the same list.
export class ImportStore {
    // above this many bytes the import shows the progress page
    static readonly LARGE = 200 * 1024 * 1024;
    static readonly EXTENSIONS = ["mcpack", "mcaddon", "mcworld"];
    static readonly KEY = Symbol("import");
    // how often the review is read again while a game on the target runs
    static readonly RECHECK_MILLIS = 2000;
    // how long the confirmation after a small import stays
    static readonly NOTICE_MILLIS = 5000;

    files = $state<string[]>([]);
    targets = $state<DataTargetView[]>([]);
    target = $state<string | null>(null);
    step = $state<"choose" | "review" | null>(null);
    review = $state<ImportReviewView | null>(null);
    // the review came from "Choose where", so it has a Back button
    fromChoose = $state(false);
    fault = $state<FaultView | null>(null);
    // where the files came from: the Explorer route words "Choose where" differently from a drop on the list
    origin = $state<"explorer" | "drop">("explorer");
    // the short confirmation after a small import
    notice = $state<string | null>(null);
    private recheck: ReturnType<typeof setTimeout> | undefined;
    // raised by cancel, so a review read that was in flight is dropped
    private generation = 0;
    private noticeTimer: ReturnType<typeof setTimeout> | undefined;

    private readonly api: ImportApi;
    private readonly navigate: Navigate;
    private readonly watch: (id: number) => Promise<JobSnapshot>;
    private readonly onimported: (tab: "worlds" | "packs" | null, target: DataTargetView) => void;
    // the instance page the import started from, or null (Explorer, the Instances list)
    private readonly here: () => string | null;
    private readonly clock: () => number;

    constructor(
        api: ImportApi,
        navigate: Navigate,
        watch: (id: number) => Promise<JobSnapshot>,
        onimported: (tab: "worlds" | "packs" | null, target: DataTargetView) => void = () => {},
        here: () => string | null = () => null,
        clock: () => number = Date.now,
    ) {
        this.api = api;
        this.navigate = navigate;
        this.watch = watch;
        this.onimported = onimported;
        this.here = here;
        this.clock = clock;
    }

    // the progress page, with the instance page and tab to come back to when the import started from one
    progressPath(tab: "worlds" | "packs" | null): string {
        const page = this.here();
        if (page === null) return "/instances/install";
        const query = new URLSearchParams({ at: String(this.clock()) });
        if (tab !== null) query.set("tab", tab);
        return `/instances/install?return=${encodeURIComponent(`${page}?${query.toString()}`)}`;
    }

    static importable(paths: readonly string[]): string[] {
        return paths.filter((path) => {
            const dot = path.lastIndexOf(".");
            return dot >= 0 && ImportStore.EXTENSIONS.includes(path.slice(dot + 1).toLowerCase());
        });
    }

    // `target` null asks where the files go; a target id goes straight to the review
    async open(paths: readonly string[], target: string | null, origin: "explorer" | "drop" = "explorer"): Promise<void> {
        const wanted = ImportStore.importable(paths);
        if (wanted.length === 0) return;
        const joining = this.step !== null;
        if (!joining) this.origin = origin;
        this.files = [...this.files, ...wanted.filter((path) => !this.files.includes(path))];
        if (joining && this.step === "review" && this.target !== null) {
            await this.load(this.target);
            return;
        }
        if (joining) return;
        this.fault = null;
        if (target !== null) {
            this.fromChoose = false;
            this.target = target;
            await this.load(target);
            return;
        }
        try {
            this.targets = await this.api.dataTargets();
        } catch (error) {
            this.fault = ApiFault.of(error);
            return;
        }
        this.target = this.targets.length === 1 ? (this.targets[0]?.id ?? null) : null;
        this.step = "choose";
    }

    choose(id: string): void {
        this.target = id;
    }

    async next(): Promise<void> {
        if (this.target === null) return;
        this.fromChoose = true;
        await this.load(this.target);
    }

    back(): void {
        this.review = null;
        this.step = "choose";
    }

    cancel(): void {
        clearTimeout(this.recheck);
        this.generation += 1;
        this.fault = null;
        this.files = [];
        this.targets = [];
        this.target = null;
        this.step = null;
        this.review = null;
        this.fromChoose = false;
    }

    async confirm(): Promise<void> {
        const review = this.review;
        if (review === null || this.target === null) return;
        const files = [...this.files];
        const target = this.target;
        let id: number;
        try {
            id = await this.api.importStart(files, target);
        } catch (error) {
            this.fault = ApiFault.of(error);
            return;
        }
        this.cancel();
        const tab = ImportPresenter.lastTab(review);
        if (review.bytes > ImportStore.LARGE) {
            this.navigate(this.progressPath(tab));
            return;
        }
        const snapshot = await this.watch(id);
        if (snapshot.state !== "done") {
            this.navigate(this.progressPath(tab));
            return;
        }
        this.show(ImportTextSet.imported(review.packs, review.worlds));
        this.onimported(ImportPresenter.lastTab(review), review.target);
    }

    private show(text: string): void {
        clearTimeout(this.noticeTimer);
        this.notice = text;
        this.noticeTimer = setTimeout(() => (this.notice = null), ImportStore.NOTICE_MILLIS);
    }

    // While a game on the target runs, the review is read again until it has closed, so the dialog unlocks.
    private async load(target: string): Promise<void> {
        clearTimeout(this.recheck);
        const generation = this.generation;
        let review: ImportReviewView;
        try {
            review = await this.api.importReview(this.files, target);
        } catch (error) {
            if (generation === this.generation) this.fault = ApiFault.of(error);
            return;
        }
        if (generation !== this.generation) return;
        this.review = review;
        this.step = "review";
        if (this.review.running !== null) this.watchRunning(target, generation);
    }

    // Reads only which games run on the target (cheap) until none does, then the full review once.
    private watchRunning(target: string, generation: number): void {
        this.recheck = setTimeout(async () => {
            if (generation !== this.generation || this.step !== "review" || this.target !== target) return;
            let running = true;
            try {
                const targets = await this.api.dataTargets();
                running = (targets.find((item) => item.id === target)?.running.length ?? 0) > 0;
            } catch {
                running = true;
            }
            if (generation !== this.generation) return;
            if (running) this.watchRunning(target, generation);
            else await this.load(target);
        }, ImportStore.RECHECK_MILLIS);
    }
}
