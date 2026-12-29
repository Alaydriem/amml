import { ApiFault } from "#lib/api/ApiFault.ts";
import type { LauncherApi } from "#lib/api/LauncherApi.ts";
import type { AgentAccessView } from "#lib/api/AgentAccessView.ts";
import type { ControlsAccessView } from "#lib/api/ControlsAccessView.ts";
import type { AboutView } from "#lib/bindings/AboutView.ts";
import type { DataOverviewView } from "#lib/bindings/DataOverviewView.ts";
import type { DownloadsView } from "#lib/bindings/DownloadsView.ts";
import type { LauncherUpdateView } from "#lib/bindings/LauncherUpdateView.ts";
import type { FaultView } from "#lib/bindings/FaultView.ts";
import type { InstanceView } from "#lib/bindings/InstanceView.ts";
import type { RegistryView } from "#lib/bindings/RegistryView.ts";
import type { SettingsView } from "#lib/bindings/SettingsView.ts";
import type { VersionView } from "#lib/bindings/VersionView.ts";
import { I18n } from "#lib/i18n/index.ts";
import { DataPresenter } from "#lib/present/DataPresenter.ts";
import { DownloadsPresenter } from "#lib/present/DownloadsPresenter.ts";
import { InstancePresenter } from "#lib/present/InstancePresenter.ts";
import { RegistryPresenter } from "#lib/present/RegistryPresenter.ts";
import { VersionPresenter } from "#lib/present/VersionPresenter.ts";
import { AgentsSettingsTextSet } from "#lib/text/AgentsSettingsTextSet.ts";
import { StreamDeckSettingsTextSet } from "#lib/text/StreamDeckSettingsTextSet.ts";
import { AboutSettingsTextSet } from "#lib/text/AboutSettingsTextSet.ts";
import { DialogsTextSet } from "#lib/text/DialogsTextSet.ts";
import { DownloadsSettingsTextSet } from "#lib/text/DownloadsSettingsTextSet.ts";
import { FaultTextSet } from "#lib/text/FaultTextSet.ts";
import { GameVersionsSettingsTextSet } from "#lib/text/GameVersionsSettingsTextSet.ts";
import { RegistriesSettingsTextSet } from "#lib/text/RegistriesSettingsTextSet.ts";
import { ReportTextSet } from "#lib/text/ReportTextSet.ts";
import { SharedDataSettingsTextSet } from "#lib/text/SharedDataSettingsTextSet.ts";
import { ShellTextSet } from "#lib/text/ShellTextSet.ts";
import { ActivityTextSet } from "#lib/text/ActivityTextSet.ts";
import {
    type AboutAuthor,
    type AboutLink,
    type BugReportLine,
    type ChoiceItem,
    type DownloadFile,
    type GameVersion,
    type Option,
    type CopySettingsStep,
    type RegistrySource,
    type SettingsCopyPreview,
    type SharedDataStats,
    type WorldLocation,
    type WorldSource,
} from "@amml/launcher-kit";
import type { HubStatus } from "#lib/api/HubStatus.ts";
import { RegistryFeed, type RegistryFeedEvents } from "./RegistryFeed.ts";
import type { Navigate } from "./Navigate.ts";

export type SettingsApi = Pick<
    typeof LauncherApi,
    | "settingsGet"
    | "settingsSetPreview"
    | "settingsSetEarlyAmml"
    | "settingsSetDefaultInstance"
    | "analyticsGet"
    | "analyticsSet"
    | "registriesGet"
    | "registriesRefresh"
    | "registryAdd"
    | "registryRemove"
    | "versionsOnDisk"
    | "versionsList"
    | "versionRemove"
    | "dataOverview"
    | "worldsCopy"
    | "instancesList"
    | "settingsCopyPreview"
    | "settingsCopy"
    | "downloadsGet"
    | "downloadRemove"
    | "downloadsRemoveUnfinished"
    | "aboutGet"
    | "hubStatus"
    | "agentsStatus"
    | "agentsSetEnabled"
    | "agentsRotate"
    | "controlsStatus"
    | "controlsSetEnabled"
    | "controlsRotate"
    | "updateCheck"
    | "updateInstall"
    | "openPath"
    | "openUrl"
>;

export type SettingsSection = "registries" | "versions" | "shared" | "downloads" | "agents" | "streamdeck" | "about";

// The settings pages and what they do.
export class SettingsStore {
    static readonly SECTIONS: readonly SettingsSection[] = [
        "registries",
        "versions",
        "shared",
        "downloads",
        "agents",
        "streamdeck",
        "about",
    ];
    static readonly VERSION_SOURCE = "github.com/MinecraftBedrockArchiver/GdkLinks";
    static readonly AUTHOR: AboutAuthor = {
        name: "Alaydriem",
        initials: "AL",
        link: "github.com/Alaydriem",
        url: "https://github.com/Alaydriem",
    };
    static readonly LINKS: AboutLink[] = [
        { id: "source", href: "https://github.com/alaydriem/amml" },
        { id: "issues", href: "https://github.com/alaydriem/amml/issues" },
        { id: "licence", href: "https://github.com/alaydriem/amml/blob/master/LICENSE" },
        { id: "notices", href: "https://github.com/alaydriem/amml/blob/master/launcher/app/NOTICES.md" },
    ];

    section = $state<SettingsSection>("registries");
    settings = $state<SettingsView | null>(null);
    registries = $state<RegistryView[]>([]);
    // the add-a-registry dialog
    addOpen = $state(false);
    addValue = $state("");
    addProblem = $state<string | undefined>(undefined);
    installed = $state<VersionView[]>([]);
    releaseCount = $state(0);
    previewCount = $state(0);
    versionsFetchedAt = $state<number | null>(null);
    pendingVersion = $state<string | null>(null);
    overview = $state<DataOverviewView | null>(null);
    downloads = $state<DownloadsView | null>(null);
    about = $state<AboutView | null>(null);
    update = $state<LauncherUpdateView | null>(null);
    analytics = $state(true);
    hub = $state<HubStatus | null>(null);
    agents = $state<AgentAccessView | null>(null);
    streamDeck = $state<ControlsAccessView | null>(null);
    // the choices of the default instance; `null` until they are read
    instanceNames = $state<string[] | null>(null);
    fault = $state<FaultView | null>(null);
    // the wizard that copies mod settings from one instance into another
    copyOpen = $state(false);
    copyStep = $state<CopySettingsStep>(1);
    copyFrom = $state<string | null>(null);
    copyTo = $state<string | null>(null);
    copyPreview = $state<SettingsCopyPreview | undefined>(undefined);
    copyInstances = $state<InstanceView[]>([]);

    readonly texts = $derived({
        shell: ShellTextSet.build(),
        registries: RegistriesSettingsTextSet.build(),
        versions: GameVersionsSettingsTextSet.build(),
        shared: SharedDataSettingsTextSet.build(),
        downloads: DownloadsSettingsTextSet.build(),
        agents: AgentsSettingsTextSet.build(),
        streamDeck: StreamDeckSettingsTextSet.build(),
        about: AboutSettingsTextSet.build(),
        addRegistry: DialogsTextSet.build().addRegistry,
        removeVersion: DialogsTextSet.removeVersion(),
    });

    private readonly api: SettingsApi;
    private readonly navigate: Navigate;
    private readonly clipboard: (text: string) => Promise<void>;
    private readonly say: (text: string) => void;
    private readonly clock: () => number;
    private readonly feed: RegistryFeed;

    constructor(
        api: SettingsApi,
        navigate: Navigate,
        clipboard: (text: string) => Promise<void>,
        say: (text: string) => void,
        registryEvents: RegistryFeedEvents,
        clock: () => number = Date.now,
    ) {
        this.api = api;
        this.navigate = navigate;
        this.clipboard = clipboard;
        this.say = say;
        this.clock = clock;
        this.feed = new RegistryFeed(registryEvents, (views) => {
            this.registries = views;
        });
    }

    stopWatching(): void {
        this.feed.stopWatching();
    }

    // a section id from the address; anything unknown is the registries page
    static sectionOf(id: string | undefined): SettingsSection {
        return SettingsStore.SECTIONS.find((section) => section === id) ?? "registries";
    }

    // the sections of the nav, in order
    get items(): Option[] {
        return this.texts.shell.settingsSections;
    }

    // Opens a page and reads what it shows.
    async open(id: string | undefined): Promise<void> {
        this.section = SettingsStore.sectionOf(id);
        this.fault = null;
        await this.guard(async () => {
            if (this.settings === null) this.settings = await this.api.settingsGet();
            switch (this.section) {
                case "registries":
                    await this.feed.load(() => this.api.registriesGet());
                    break;
                case "versions":
                    await this.loadVersions();
                    break;
                case "shared":
                    this.overview = await this.api.dataOverview();
                    break;
                case "downloads":
                    this.downloads = await this.api.downloadsGet();
                    break;
                case "agents":
                    this.agents = await this.agentsOrOff();
                    break;
                case "streamdeck":
                    this.streamDeck = await this.streamDeckOrOff();
                    // the default can change outside this page, so it is read at each visit
                    this.settings = await this.api.settingsGet();
                    this.instanceNames = (await this.api.instancesList()).map((instance) => instance.name);
                    break;
                case "about":
                    this.about = await this.api.aboutGet();
                    this.update = await this.checkUpdate();
                    this.analytics = await this.api.analyticsGet();
                    this.hub = await this.hubStatus();
                    break;
            }
        });
    }

    // when the status cannot be read the page still draws the switch, as off
    private async agentsOrOff(): Promise<AgentAccessView> {
        try {
            return await this.api.agentsStatus();
        } catch {
            return { enabled: false, hubUrl: "", pairingCommand: null, pairingJson: null };
        }
    }

    private async streamDeckOrOff(): Promise<ControlsAccessView> {
        try {
            return await this.api.controlsStatus();
        } catch {
            return { enabled: false, url: "", pairing: null };
        }
    }

    // the nav picked a section
    pick(id: string): void {
        this.navigate(`/settings/${id}`);
    }

    back(): void {
        this.navigate("/instances");
    }

    // ---- registries ----

    sources(): RegistrySource[] {
        const now = this.clock();
        return this.registries.map((view) => RegistryPresenter.toSource(view, now));
    }

    openAdd(): void {
        this.addOpen = true;
        this.addValue = "";
        this.addProblem = undefined;
    }

    setAddValue(value: string): void {
        this.addValue = value;
        this.addProblem = undefined;
    }

    closeAdd(): void {
        this.addOpen = false;
    }

    // A refused address keeps the dialog open and says why.
    async add(url: string): Promise<void> {
        try {
            await this.api.registryAdd(url);
            this.addOpen = false;
            this.registries = await this.api.registriesRefresh();
        } catch (error) {
            this.addProblem = SettingsStore.problemOf(ApiFault.of(error));
        }
    }

    // the row's id is the registry's cache key
    async removeRegistry(id: string): Promise<void> {
        const view = this.registries.find((held) => held.id === id);
        if (!view || view.official) return;
        await this.guard(async () => {
            await this.api.registryRemove(view.base);
            this.registries = await this.api.registriesRefresh();
        });
    }

    // The registries then show the status of the other copy of each one, so the list is asked again.
    async setEarlyAmml(on: boolean): Promise<void> {
        await this.guard(async () => {
            await this.api.settingsSetEarlyAmml(on);
            this.settings = await this.api.settingsGet();
            this.registries = await this.api.registriesRefresh();
        });
    }

    // ---- game versions ----

    async setPreview(on: boolean): Promise<void> {
        await this.guard(async () => {
            await this.api.settingsSetPreview(on);
            this.settings = await this.api.settingsGet();
        });
    }

    gameVersions(): GameVersion[] {
        return this.installed.map((view) => VersionPresenter.toGameVersion(view));
    }

    // the age of the version list, or a plain word before it has been read
    versionsFetched(): string {
        if (this.versionsFetchedAt === null) return I18n.t("never");
        return this.agoText(this.versionsFetchedAt);
    }

    async refreshVersions(): Promise<void> {
        await this.guard(() => this.loadVersions());
    }

    // The player asked to remove a version; nothing is removed until the confirmation.
    askRemoveVersion(version: string): void {
        this.pendingVersion = version;
    }

    cancelRemoveVersion(): void {
        this.pendingVersion = null;
    }

    async confirmRemoveVersion(): Promise<void> {
        const version = this.pendingVersion;
        if (version === null) return;
        this.pendingVersion = null;
        await this.guard(async () => {
            await this.api.versionRemove(version);
            this.installed = await this.api.versionsOnDisk();
        });
    }

    versionsFolder(): string {
        const logs = this.settings?.logsDir ?? "";
        const root = logs.replace(/\\launcher\\logs$/, "");
        return InstancePresenter.shownFolder(`${root}\\versions`);
    }

    // ---- shared data ----

    stats(): SharedDataStats | null {
        return this.overview === null ? null : DataPresenter.toStats(this.overview);
    }

    locations(): WorldLocation[] {
        return this.overview === null ? [] : DataPresenter.toLocations(this.overview);
    }

    worldSources(): WorldSource[] {
        return this.overview === null
            ? []
            : DataPresenter.toSources(
                  this.overview.sources,
                  { appdata: I18n.t("Minecraft (without AMML)"), instance: I18n.t("{instance} (own folder)") },
                  this.clock(),
              );
    }

    async openSharedFolder(): Promise<void> {
        if (this.overview) await this.guard(() => this.api.openPath(this.overview?.folder ?? ""));
    }

    // each instance as a card: its game and mod count, and when it was last played; a running one cannot be picked
    copyOptions(): ChoiceItem[] {
        const now = this.clock();
        return this.copyInstances.map((instance) => {
            const mods = I18n.tn("{count} mod", "{count} mods", instance.modCount).replace("{count}", String(instance.modCount));
            const card = { id: instance.name, title: instance.name, detail: `${instance.game} · ${mods}` };
            if (instance.runningSince !== null) return { ...card, meta: I18n.t("Running"), disabled: true };
            return instance.lastPlayed === null ? card : { ...card, meta: ActivityTextSet.ago(now - instance.lastPlayed) };
        });
    }

    async openCopyWizard(): Promise<void> {
        await this.guard(async () => {
            this.copyInstances = await this.api.instancesList();
            this.copyStep = 1;
            this.copyFrom = null;
            this.copyTo = null;
            this.copyPreview = undefined;
            this.copyOpen = true;
        });
    }

    setCopySource(name: string): void {
        if (this.pickable(name)) this.copyFrom = name;
    }

    setCopyTarget(name: string): void {
        if (this.pickable(name) && name !== this.copyFrom) this.copyTo = name;
    }

    // The next step; the review reads both instances when it opens.
    async copyNext(): Promise<void> {
        if (this.copyStep === 1 && this.copyFrom !== null) {
            if (this.copyTo === this.copyFrom) this.copyTo = null;
            this.copyStep = 2;
        } else if (this.copyStep === 2 && this.copyFrom !== null && this.copyTo !== null) {
            const from = this.copyFrom;
            const to = this.copyTo;
            this.copyStep = 3;
            this.copyPreview = undefined;
            try {
                const view = await this.api.settingsCopyPreview(from, to);
                if (this.copyStep === 3 && this.copyFrom === from && this.copyTo === to) {
                    this.copyPreview = DataPresenter.toCopyPreview(view);
                }
            } catch (error) {
                // a review that cannot be read goes back to the target step, with the fault shown
                if (this.copyStep === 3) this.copyStep = 2;
                this.fault = ApiFault.of(error);
            }
        }
    }

    copyBack(): void {
        if (this.copyStep === 3) this.copyPreview = undefined;
        if (this.copyStep > 1) this.copyStep = (this.copyStep - 1) as CopySettingsStep;
    }

    closeCopyWizard(): void {
        this.copyOpen = false;
    }

    // the copy runs as a job; its progress is on the install screen
    async copySettings(): Promise<void> {
        const from = this.copyFrom;
        const to = this.copyTo;
        const listed = (this.copyPreview?.copied.length ?? 0) > 0;
        if (this.copyStep !== 3 || from === null || to === null || !listed) return;
        await this.guard(async () => {
            await this.api.settingsCopy(from, to);
            this.copyOpen = false;
            this.navigate("/instances/install");
        });
    }

    private pickable(name: string): boolean {
        const option = this.copyOptions().find((entry) => entry.id === name);
        return option !== undefined && option.disabled !== true;
    }

    // copying runs as a job; its progress is on the install screen
    async copyWorlds(id: string): Promise<void> {
        await this.guard(async () => {
            await this.api.worldsCopy(id);
            this.navigate("/instances/install");
        });
    }

    // ---- downloads ----

    downloadFiles(): DownloadFile[] {
        return this.downloads === null ? [] : DownloadsPresenter.toFiles(this.downloads, this.clock());
    }

    async removeFile(id: string): Promise<void> {
        await this.guard(async () => {
            await this.api.downloadRemove(id);
            this.downloads = await this.api.downloadsGet();
        });
    }

    async removeUnfinished(): Promise<void> {
        await this.guard(async () => {
            await this.api.downloadsRemoveUnfinished();
            this.downloads = await this.api.downloadsGet();
        });
    }

    // ---- agents ----

    // The switch shows what the backend answers, so a refused change leaves it where it was.
    async setAgentsEnabled(on: boolean): Promise<void> {
        await this.guard(async () => {
            this.agents = await this.api.agentsSetEnabled(on);
        });
    }

    async rotateAgents(): Promise<void> {
        await this.guard(async () => {
            this.agents = await this.api.agentsRotate();
        });
    }

    // ---- stream deck ----

    async setStreamDeckEnabled(on: boolean): Promise<void> {
        await this.guard(async () => {
            this.streamDeck = await this.api.controlsSetEnabled(on);
        });
    }

    async rotateStreamDeck(): Promise<void> {
        await this.guard(async () => {
            this.streamDeck = await this.api.controlsRotate();
        });
    }

    // the list shows what the settings then hold, so a refused change leaves it where it was
    async setDefaultInstance(name: string | null): Promise<void> {
        await this.guard(async () => {
            await this.api.settingsSetDefaultInstance(name);
            this.settings = await this.api.settingsGet();
        });
    }

    // ---- pairing ----

    // The pairing text goes to the clipboard and nowhere else.
    async copyPairing(text: string): Promise<void> {
        await this.guard(async () => {
            await this.clipboard(text);
            this.say(I18n.t("Pairing text copied"));
        });
    }

    // ---- about ----

    // The switch moves at once; a refused change puts the old value back.
    async setAnalytics(on: boolean): Promise<void> {
        const before = this.analytics;
        this.analytics = on;
        try {
            await this.api.analyticsSet(on);
        } catch {
            // the backend may have kept the change, so ask it; keep the old value when it cannot answer
            try {
                this.analytics = await this.api.analyticsGet();
            } catch {
                this.analytics = before;
            }
        }
    }

    platform(): string {
        return I18n.t("Windows x64");
    }

    report(): BugReportLine[] {
        return this.about === null ? [] : ReportTextSet.lines(this.about, this.clock(), this.hub);
    }

    // Opens the author, a project link or the logs folder.
    async openLink(href: string): Promise<void> {
        if (href.startsWith("/settings/")) {
            this.navigate(href);
            return;
        }
        await this.guard(() => (href.startsWith("https://") ? this.api.openUrl(href) : this.api.openPath(href)));
    }

    // A refused call leaves the line at "not connected".
    private async hubStatus(): Promise<HubStatus | null> {
        try {
            return await this.api.hubStatus();
        } catch {
            return null;
        }
    }

    // The updater answers `null` when there is nothing newer or the check failed; a refused call is no update either.
    private async checkUpdate(): Promise<LauncherUpdateView | null> {
        try {
            return await this.api.updateCheck();
        } catch {
            return null;
        }
    }

    async installUpdate(): Promise<void> {
        await this.guard(() => this.api.updateInstall());
    }

    async copyReport(report: string): Promise<void> {
        await this.guard(async () => {
            await this.clipboard(report);
            this.say(I18n.t("Report copied"));
        });
    }

    private async loadVersions(): Promise<void> {
        this.installed = await this.api.versionsOnDisk();
        try {
            const [release, preview] = await Promise.all([this.api.versionsList("release"), this.api.versionsList("preview")]);
            this.releaseCount = release.length;
            this.previewCount = preview.length;
            this.versionsFetchedAt = this.clock();
        } catch {
            // the lists need the network and a free launcher; the installed versions still show
        }
    }

    private agoText(time: number): string {
        const seconds = Math.max(0, Math.round((this.clock() - time) / 1000));
        return seconds < 60 ? I18n.t("just now") : I18n.tf("{n} min ago", { n: Math.floor(seconds / 60) });
    }

    // the sentence a dialog shows for a refused address; the error's own text stays out of it
    private static problemOf(fault: FaultView): string {
        return FaultTextSet.build(fault.kind, fault.values).title;
    }

    private async guard(work: () => Promise<unknown>): Promise<void> {
        try {
            await work();
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
    }
}
