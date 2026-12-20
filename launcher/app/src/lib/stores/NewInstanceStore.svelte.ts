import { ApiFault } from "#lib/api/ApiFault.ts";
import type { LauncherApi } from "#lib/api/LauncherApi.ts";
import type { FaultView } from "#lib/bindings/FaultView.ts";
import type { InstanceView } from "#lib/bindings/InstanceView.ts";
import type { NameProblemView } from "#lib/bindings/NameProblemView.ts";
import type { VersionView } from "#lib/bindings/VersionView.ts";
import { VersionPresenter } from "#lib/present/VersionPresenter.ts";
import { NameProblemTextSet } from "#lib/text/NameProblemTextSet.ts";
import { NewInstanceTextSet } from "#lib/text/NewInstanceTextSet.ts";
import { CatalogPresenter } from "#lib/present/CatalogPresenter.ts";
import { NewInstanceModsTextSet } from "#lib/text/NewInstanceModsTextSet.ts";
import {
    NewInstanceModsScreenRules,
    type Channel,
    type DataMode,
    type GameVersion,
    type ModCard,
    type NewInstanceSummary,
    type Option,
} from "@amml/launcher-kit";
import { I18n } from "#lib/i18n/index.ts";
import type { Navigate } from "./Navigate.ts";

export type NewInstanceApi = Pick<
    typeof LauncherApi,
    "versionsList" | "settingsGet" | "instancesList" | "nameProblem" | "instanceCreate" | "newInstanceMods" | "modsList"
>;

// The new instance screen: step 1 holds the versions of a channel, the name and where the worlds live; step 2 the mods.
export class NewInstanceStore {
    // the size on disk the summary shows for a version that is not in the store yet; the real size is known once it is
    static readonly TYPICAL_BYTES = 2_000_000_000;

    channel = $state<Channel>("release");
    previewOn = $state(false);
    versions = $state<VersionView[]>([]);
    // true from the start until the versions of the current channel are read
    versionsLoading = $state(true);
    selectedVersion = $state<string | undefined>(undefined);
    name = $state("");
    dataMode = $state<DataMode>("shared");
    takenNames = $state<string[]>([]);
    instances = $state<InstanceView[]>([]);
    // the instance whose mod settings the new one gets; null for no copy
    copyFrom = $state<string | null>(null);
    problem = $state<NameProblemView | null>(null);
    fault = $state<FaultView | null>(null);
    step = $state<1 | 2>(1);
    mods = $state<ModCard[]>([]);
    selected = $state<string[]>([]);
    // the mods of the copy source, read with the mod list; empty without a source
    sourceMods = $state<{ id: string; name: string }[]>([]);
    modsLoading = $state(false);
    creating = $state(false);

    readonly text = $derived(NewInstanceTextSet.build());
    readonly modsText = $derived(NewInstanceModsTextSet.build());
    // every instance; a running one shows but cannot be picked
    readonly copySources = $derived<Option[]>(
        this.instances.map((instance) =>
            instance.runningSince === null
                ? { id: instance.name, label: instance.name }
                : { id: instance.name, label: I18n.tf("{name} · running, close it first", { name: instance.name }), disabled: true },
        ),
    );
    readonly notCopied = $derived(NewInstanceModsScreenRules.notCopied(this.sourceMods, this.selected));
    readonly canCreateMods = $derived(this.step === 2 && !this.modsLoading && this.fault === null && !this.creating);
    readonly gameVersions = $derived<GameVersion[]>(this.versions.map((view) => VersionPresenter.toGameVersion(view)));
    // the kit form refuses a name that is taken; a name the bridge says is taken is passed on as taken
    readonly kitTakenNames = $derived(this.problem === "taken" ? [...this.takenNames, this.name.trim()] : this.takenNames);
    // why a bad name is refused, for the line under the field
    readonly problemText = $derived(NameProblemTextSet.text(this.problem));
    readonly chosen = $derived(this.versions.find((view) => view.version === this.selectedVersion));
    readonly summary = $derived<NewInstanceSummary>({
        ammlVersion: this.chosen?.amml ?? "",
        defaultMods: this.chosen?.defaultMods ?? 0,
        diskBytes: this.chosen?.size ?? NewInstanceStore.TYPICAL_BYTES,
    });
    readonly canCreate = $derived(
        this.problem === null &&
            this.name.trim() !== "" &&
            this.chosen !== undefined &&
            this.chosen.state !== "unsupported",
    );

    private readonly api: NewInstanceApi;
    private readonly navigate: Navigate;
    // counts the mod list loads; a result that is not of the newest load is dropped
    private modsLoad = 0;
    // counts the version list loads, for the same reason
    private versionsLoad = 0;

    constructor(api: NewInstanceApi, navigate: Navigate) {
        this.api = api;
        this.navigate = navigate;
    }

    async load(): Promise<void> {
        try {
            const [settings, instances] = await Promise.all([this.api.settingsGet(), this.api.instancesList()]);
            this.previewOn = settings.preview;
            this.instances = instances;
            this.takenNames = instances.map((instance) => instance.name);
            await this.loadVersions();
        } catch (error) {
            this.fault = ApiFault.of(error);
            this.versionsLoading = false;
        }
    }

    // The preview channel shows only when the settings turn preview builds on.
    channels(): Channel[] {
        return this.previewOn ? ["release", "preview"] : ["release"];
    }

    async setChannel(channel: Channel): Promise<void> {
        if (channel === "preview" && !this.previewOn) return;
        this.channel = channel;
        await this.loadVersions();
    }

    setVersion(version: string): void {
        this.selectedVersion = version;
    }

    setDataMode(mode: DataMode): void {
        this.dataMode = mode;
    }

    // A running instance cannot be the source: its files may be in the middle of a write.
    setCopyFrom(name: string | null): void {
        const source = this.copySources.find((option) => option.id === name);
        if (name !== null && (source === undefined || source.disabled === true)) return;
        this.copyFrom = name;
    }

    // Each change of the name asks the bridge whether the name can be used.
    async setName(name: string): Promise<void> {
        this.name = name;
        try {
            const problem = await this.api.nameProblem(name);
            if (this.name === name) this.problem = problem;
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
    }

    // Moves to the mod step and loads the mods of the chosen version, all ticked but the optional ones and those that need a newer AMML.
    async next(): Promise<void> {
        if (!this.canCreate || this.selectedVersion === undefined) return;
        this.fault = null;
        this.step = 2;
        await this.loadMods(this.selectedVersion);
    }

    // The retry of the fault banner. On the mod step it clears the fault and loads the mod list again when the list is
    // empty; a list that is there keeps its ticks. On the first step it loads the versions again.
    async retry(): Promise<void> {
        if (this.step === 1) {
            await this.load();
            return;
        }
        this.fault = null;
        if (this.mods.length === 0 && this.selectedVersion !== undefined) await this.loadMods(this.selectedVersion);
    }

    // Returns to the first step; the mod list is dropped and loads again on the next Next.
    back(): void {
        this.modsLoad += 1;
        this.step = 1;
        this.mods = [];
        this.selected = [];
        this.sourceMods = [];
        this.modsLoading = false;
        this.fault = null;
    }

    toggle(id: string, checked: boolean): void {
        this.selected = NewInstanceModsScreenRules.toggle(this.mods, this.selected, id, checked);
    }

    // Starts the install of the ticked mods and shows its progress. Runs once while a start is under way.
    async create(): Promise<void> {
        if (!this.canCreateMods || !this.canCreate || this.selectedVersion === undefined) return;
        this.creating = true;
        try {
            await this.api.instanceCreate(
                this.name.trim(),
                this.selectedVersion,
                this.channel === "preview",
                this.dataMode === "own",
                [...this.selected],
                this.copyFrom,
            );
            this.navigate("/instances/install");
        } catch (error) {
            this.fault = ApiFault.of(error);
            this.creating = false;
        }
    }

    cancel(): void {
        this.navigate("/instances");
    }

    private async loadMods(version: string): Promise<void> {
        const load = ++this.modsLoad;
        this.modsLoading = true;
        this.mods = [];
        this.selected = [];
        try {
            const source = this.copyFrom;
            const [views, sourceMods] = await Promise.all([
                this.api.newInstanceMods(version),
                source === null ? Promise.resolve(null) : this.api.modsList(source),
            ]);
            if (load !== this.modsLoad || this.step !== 2) return;
            const coreNote = this.modsText.core;
            this.mods = views.map((view) => CatalogPresenter.toNewInstanceCard(view, coreNote));
            this.sourceMods = (sourceMods ?? []).map((mod) => ({ id: mod.id, name: mod.title ?? mod.id }));
            this.selected =
                sourceMods === null
                    ? NewInstanceModsScreenRules.initial(this.mods)
                    : NewInstanceModsScreenRules.fromSource(this.mods, sourceMods.map((mod) => mod.id));
        } catch (error) {
            if (load === this.modsLoad && this.step === 2) this.fault = ApiFault.of(error);
        } finally {
            if (load === this.modsLoad) this.modsLoading = false;
        }
    }

    private async loadVersions(): Promise<void> {
        const load = ++this.versionsLoad;
        this.versionsLoading = true;
        try {
            const versions = await this.api.versionsList(this.channel);
            if (load !== this.versionsLoad) return;
            this.versions = versions;
            const usable = this.versions.filter((view) => view.state !== "unsupported");
            if (!usable.some((view) => view.version === this.selectedVersion)) {
                this.selectedVersion = usable[0]?.version;
            }
        } finally {
            if (load === this.versionsLoad) this.versionsLoading = false;
        }
    }
}
