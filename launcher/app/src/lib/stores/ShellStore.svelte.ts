import type { LauncherApi } from "#lib/api/LauncherApi.ts";
import type { FaultView } from "#lib/bindings/FaultView.ts";
import type { RegistryView } from "#lib/bindings/RegistryView.ts";
import { RegistryFeed, type RegistryFeedEvents } from "./RegistryFeed.ts";
import { ActivityTextSet } from "#lib/text/ActivityTextSet.ts";
import { ShellTextSet } from "#lib/text/ShellTextSet.ts";

export type ShellApi = Pick<
    typeof LauncherApi,
    | "registriesGet"
    | "registriesRefresh"
    | "settingsGet"
    | "aboutGet"
    | "checksRun"
    | "startupFault"
    | "launchFaultTake"
    | "setupGet"
    | "openPath"
>;

// What the title bar, the status bar and the start-up banner show, for every route.
export class ShellStore {
    static readonly KEY = Symbol("amml-shell");
    // how long a status bar message stays
    static readonly MESSAGE_MILLIS = 3000;

    official = $state<RegistryView | null>(null);
    // every registry as the last refresh saw it
    registries = $state<RegistryView[]>([]);
    launcherVersion = $state("");
    dataPath = $state("");
    logsDir = $state("");
    storeVersion = $state<string | undefined>(undefined);
    // a cut-off install the launcher finished at start; shown on the instance list until the player presses its action
    startupFault = $state<FaultView | null>(null);
    // why a launch from the command line or a control failed; shown on the instance list until the player presses its action
    launchFault = $state<FaultView | null>(null);
    message = $state<string | undefined>(undefined);
    refreshing = $state(false);

    readonly texts = $derived(ShellTextSet.build());

    private readonly api: ShellApi;
    private readonly clock: () => number;
    private readonly feed: RegistryFeed;
    private messageTimer: ReturnType<typeof setTimeout> | undefined;

    constructor(api: ShellApi, registryEvents: RegistryFeedEvents, clock: () => number = Date.now) {
        this.api = api;
        this.clock = clock;
        this.feed = new RegistryFeed(registryEvents, (views) => this.show(views));
    }

    // "/setup/checks" until the settings exist, else "/instances"
    async landing(): Promise<string> {
        const setup = await this.api.setupGet();
        return setup.needed ? "/setup/checks" : "/instances";
    }

    // Loads what the bars show. A part that fails stays empty; the routes still work. The registries come from
    // the launcher's stored list and its events; the background refresh does the asking.
    async start(): Promise<void> {
        await Promise.all([
            this.loadSettings(),
            this.loadVersions(),
            this.loadStartupFault(),
            this.loadLaunchFault(),
            this.loadRegistries(),
        ]);
    }

    // asks every registry again; the title bar shows how long ago the official one answered
    async refresh(): Promise<void> {
        this.refreshing = true;
        try {
            this.show(await this.api.registriesRefresh());
        } catch {
            // a busy launcher or a dead network leaves the last answer on screen
        } finally {
            this.refreshing = false;
        }
    }

    // the age of the official registry's answer, or nothing while it has none
    registryFetched(): string | undefined {
        const fetched = this.official?.fetched;
        return fetched === null || fetched === undefined ? undefined : ActivityTextSet.ago(this.clock() - fetched);
    }

    dismissStartupFault(): void {
        this.startupFault = null;
    }

    dismissLaunchFault(): void {
        this.launchFault = null;
    }

    async showLog(): Promise<void> {
        if (this.logsDir !== "") await this.api.openPath(this.logsDir);
    }

    // shows `text` in the status bar for a moment
    say(text: string): void {
        this.message = text;
        if (this.messageTimer !== undefined) clearTimeout(this.messageTimer);
        this.messageTimer = setTimeout(() => {
            this.message = undefined;
            this.messageTimer = undefined;
        }, ShellStore.MESSAGE_MILLIS);
    }

    dispose(): void {
        this.feed.stopWatching();
        if (this.messageTimer !== undefined) clearTimeout(this.messageTimer);
    }

    private show(views: RegistryView[]): void {
        this.registries = views;
        this.official = views.find((view) => view.official) ?? null;
    }

    private async loadRegistries(): Promise<void> {
        try {
            await this.feed.load(() => this.api.registriesGet());
        } catch {
            // the bar stays empty until an event brings the list
        }
    }

    private async loadSettings(): Promise<void> {
        try {
            const settings = await this.api.settingsGet();
            this.dataPath = settings.dataDir;
            this.logsDir = settings.logsDir;
        } catch {
            // the bar stays empty
        }
    }

    private async loadVersions(): Promise<void> {
        try {
            this.launcherVersion = (await this.api.aboutGet()).launcherVersion;
            const store = (await this.api.checksRun()).find((check) => check.id === "store");
            this.storeVersion = store?.state === "ok" ? (store.version ?? undefined) : undefined;
        } catch {
            // the bar stays empty
        }
    }

    // The launcher gives a fault once, so an empty answer keeps the one already shown.
    async loadLaunchFault(): Promise<void> {
        try {
            this.launchFault = (await this.api.launchFaultTake()) ?? this.launchFault;
        } catch {
            // the log has the reason
        }
    }

    // The recovery runs on its own thread at start, so the answer may come after the first look; the instance list asks again.
    async loadStartupFault(): Promise<void> {
        try {
            this.startupFault = await this.api.startupFault();
        } catch {
            this.startupFault = null;
        }
    }
}
