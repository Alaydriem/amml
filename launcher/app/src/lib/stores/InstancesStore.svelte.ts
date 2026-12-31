import { ApiFault } from "#lib/api/ApiFault.ts";
import type { LauncherApi } from "#lib/api/LauncherApi.ts";
import type { DataTargetView } from "#lib/bindings/DataTargetView.ts";
import type { FaultView } from "#lib/bindings/FaultView.ts";
import type { InstanceView } from "#lib/bindings/InstanceView.ts";
import { InstancePresenter } from "#lib/present/InstancePresenter.ts";
import { DialogsTextSet } from "#lib/text/DialogsTextSet.ts";
import { ImportTextSet } from "#lib/text/ImportTextSet.ts";
import { FirstRunAdoptTextSet } from "#lib/text/FirstRunAdoptTextSet.ts";
import { InstancesTextSet } from "#lib/text/InstancesTextSet.ts";
import type { DropTarget, Instance } from "@amml/launcher-kit";
import { ImportStore } from "./ImportStore.svelte.ts";
import type { Navigate } from "./Navigate.ts";

export type InstancesApi = Pick<
    typeof LauncherApi,
    | "instancesList"
    | "instanceLaunch"
    | "instanceDelete"
    | "openPath"
    | "dataTargets"
    | "settingsGet"
    | "settingsSetDefaultInstance"
>;

export type LaunchedEvents = {
    subscribeLaunched(receive: () => void): Promise<() => void>;
};

// The instance list: launch, open, open the folder and delete.
export class InstancesStore {
    // how often the list is read while a game runs
    static readonly POLL_MILLIS = 2000;

    views = $state<InstanceView[]>([]);
    loaded = $state(false);
    // the name the settings hold; it can be that of an instance that is gone
    defaultInstance = $state<string | null>(null);
    // the instance the player asked to delete and has not confirmed yet
    pendingDelete = $state<InstanceView | null>(null);
    fault = $state<FaultView | null>(null);
    // the data folders, so a row under a dragged file names the folder it would go to
    targets = $state<DataTargetView[]>([]);
    // the rows a drop would go to now; null when the cursor is not on a row
    dropTarget = $state<DropTarget | null>(null);
    private overTarget: string | null = null;

    readonly text = $derived(InstancesTextSet.build());
    readonly menu = $derived(InstancesTextSet.instanceMenu());
    readonly deleteText = $derived(DialogsTextSet.build().deleteInstance);

    private readonly api: InstancesApi;
    private readonly navigate: Navigate;
    private readonly clock: () => number;
    // `target` is the data target of the row the files were dropped on, or null for "Choose where"
    private readonly ondrop: (paths: string[], target: string | null) => Promise<void>;
    private timer: ReturnType<typeof setInterval> | undefined;
    private unwatch: (() => void) | undefined;
    private disposed = false;

    constructor(
        api: InstancesApi,
        navigate: Navigate,
        clock: () => number = Date.now,
        ondrop: (paths: string[], target: string | null) => Promise<void> = async () => {},
    ) {
        this.api = api;
        this.navigate = navigate;
        this.clock = clock;
        this.ondrop = ondrop;
    }

    // The row under the cursor while files are dragged (its instance name), or null off the rows. Every instance on
    // that row's data folder becomes the target.
    dropOver(instance: string | null): void {
        const target = instance === null ? undefined : this.targets.find((entry) => entry.instances.includes(instance));
        if (target === undefined) {
            this.overTarget = null;
            this.dropTarget = null;
            return;
        }
        if (this.overTarget === target.id && this.dropTarget !== null) return;
        const text = ImportTextSet.dropOnList();
        const listed = this.views.map((view) => view.name);
        this.overTarget = target.id;
        this.dropTarget = {
            ids: target.instances.filter((name) => listed.includes(name)),
            title: target.shared ? text.shared : text.here,
            detail: target.shared ? text.sharedDetail : text.ownDetail,
        };
    }

    dropLeave(): void {
        this.overTarget = null;
        this.dropTarget = null;
    }

    // Import files dropped on a row go to the review for its data folder; dropped elsewhere they go to "Choose
    // where". Other files are ignored.
    async drop(paths: readonly string[], instance: string | null = null): Promise<void> {
        this.dropOver(instance);
        const target = this.overTarget;
        this.dropLeave();
        const wanted = ImportStore.importable(paths);
        if (wanted.length > 0) await this.ondrop(wanted, target);
    }

    // the instances in the kit's model, worded for now
    instances(): Instance[] {
        const unknown = { unknownVersion: FirstRunAdoptTextSet.build().adopted.unknownVersion };
        const now = this.clock();
        return this.ordered().map((view) => InstancePresenter.toInstance(view, unknown, now, this.defaultInstance));
    }

    // the default instance first, then the others in the order they were read
    private ordered(): InstanceView[] {
        const isDefault = (view: InstanceView) => view.name === this.defaultInstance;
        return [...this.views.filter(isDefault), ...this.views.filter((view) => !isDefault(view))];
    }

    // A game started from outside the window shows at once: with no game running nothing else reads the list.
    async watch(events: LaunchedEvents): Promise<void> {
        const unwatch = await events.subscribeLaunched(() => void this.load());
        // the page may be gone before the listener is ready
        if (this.disposed) unwatch();
        else this.unwatch = unwatch;
    }

    async load(): Promise<void> {
        // read with the list, so the rows show with their mark
        const marked = this.readDefault();
        try {
            this.views = await this.api.instancesList();
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
        await marked;
        this.loaded = true;
        this.schedule();
        // the rows show first; without the targets a drop on a row still works: it asks where
        this.targets = await this.api.dataTargets().catch(() => this.targets);
    }

    async launch(name: string): Promise<void> {
        try {
            this.fault = null;
            await this.api.instanceLaunch(name);
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
        await this.load();
    }

    open(name: string): void {
        this.navigate(`/instances/${encodeURIComponent(name)}`);
    }

    newInstance(): void {
        this.navigate("/instances/new");
    }

    // the banner's action opens the first instance that has updates
    review(): void {
        const first = this.ordered().find((view) => view.updateCount > 0);
        if (first) this.open(first.name);
    }

    async menuAction(name: string, itemId: string): Promise<void> {
        const view = this.views.find((held) => held.name === name);
        if (!view) return;
        if (itemId === "open-folder") {
            try {
                await this.api.openPath(view.folder);
            } catch (error) {
                this.fault = ApiFault.of(error);
            }
        } else if (itemId === "delete") {
            this.pendingDelete = view;
        } else if (itemId === "set-default") {
            await this.saveDefault(view.name);
        } else if (itemId === "clear-default") {
            await this.saveDefault(null);
        }
    }

    // the mark shows what the settings then hold, so a failed save leaves it where it was
    private async saveDefault(name: string | null): Promise<void> {
        try {
            this.fault = null;
            await this.api.settingsSetDefaultInstance(name);
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
        await this.readDefault();
    }

    // the list is of use without the mark, so a failed read keeps the last one
    private async readDefault(): Promise<void> {
        try {
            this.defaultInstance = (await this.api.settingsGet()).defaultInstance;
        } catch {
            return;
        }
    }

    // The folder goes only after this call, with the instance name as the confirmation text.
    async confirmDelete(): Promise<void> {
        const view = this.pendingDelete;
        if (!view) return;
        this.pendingDelete = null;
        try {
            await this.api.instanceDelete(view.name, view.name);
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
        await this.load();
    }

    cancelDelete(): void {
        this.pendingDelete = null;
    }

    dispose(): void {
        this.disposed = true;
        this.unwatch?.();
        this.stopPolling();
    }

    // The list is read again every two seconds while some instance runs, and not otherwise.
    private schedule(): void {
        const running = this.views.some((view) => view.runningSince !== null);
        if (running && this.timer === undefined) {
            this.timer = setInterval(() => void this.load(), InstancesStore.POLL_MILLIS);
        } else if (!running) {
            this.stopPolling();
        }
    }

    private stopPolling(): void {
        if (this.timer !== undefined) {
            clearInterval(this.timer);
            this.timer = undefined;
        }
    }
}
