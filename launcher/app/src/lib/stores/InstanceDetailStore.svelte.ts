import { ApiFault } from "#lib/api/ApiFault.ts";
import type { LauncherApi } from "#lib/api/LauncherApi.ts";
import type { DataTargetView } from "#lib/bindings/DataTargetView.ts";
import type { FaultView } from "#lib/bindings/FaultView.ts";
import type { InstanceView } from "#lib/bindings/InstanceView.ts";
import type { ModView } from "#lib/bindings/ModView.ts";
import type { PackView } from "#lib/bindings/PackView.ts";
import type { WorldView } from "#lib/bindings/WorldView.ts";
import { ImportPresenter } from "#lib/present/ImportPresenter.ts";
import { ImportTextSet } from "#lib/text/ImportTextSet.ts";
import type { RegistryView } from "#lib/bindings/RegistryView.ts";
import { InstancePresenter } from "#lib/present/InstancePresenter.ts";
import { ModPresenter } from "#lib/present/ModPresenter.ts";
import { DialogsTextSet } from "#lib/text/DialogsTextSet.ts";
import { FirstRunAdoptTextSet } from "#lib/text/FirstRunAdoptTextSet.ts";
import { InstanceDetailTextSet } from "#lib/text/InstanceDetailTextSet.ts";
import { InstancesTextSet } from "#lib/text/InstancesTextSet.ts";
import { ModNoteTextSet } from "#lib/text/ModNoteTextSet.ts";
import type { InstalledMod, Instance, InstanceDetailTab, Pack, World } from "@amml/launcher-kit";
import type { Navigate } from "./Navigate.ts";

export type InstanceDetailApi = Pick<
    typeof LauncherApi,
    | "instanceGet"
    | "modsList"
    | "modSetEnabled"
    | "modRemove"
    | "modsUpdate"
    | "ammlUpdate"
    | "openPath"
    | "instanceLaunch"
    | "instanceDelete"
    | "instanceWorlds"
    | "instancePacks"
    | "dataTargets"
    | "settingsGet"
    | "settingsSetDefaultInstance"
>;

// The page of one instance: its mods and the actions on them.
export class InstanceDetailStore {
    private static readonly MANAGER_ID = "@amml/modmanager";

    instance = $state<InstanceView | null>(null);
    mods = $state<ModView[]>([]);
    loaded = $state(false);
    defaultInstance = $state<string | null>(null);
    fault = $state<FaultView | null>(null);
    // the mod the player asked to remove and has not confirmed yet
    pendingRemove = $state<ModView | null>(null);
    pendingDelete = $state(false);
    tab = $state<InstanceDetailTab>("mods");
    // the search text of the worlds or packs tab; a tab change clears it
    query = $state("");
    worlds = $state<WorldView[]>([]);
    packs = $state<PackView[]>([]);
    // the data folder this instance uses
    target = $state<DataTargetView | null>(null);

    readonly text = $derived(InstanceDetailTextSet.build());
    readonly headerText = $derived(InstancesTextSet.instanceHeader());
    readonly headerMenu = $derived(InstancesTextSet.defaultMenu());
    readonly removeText = $derived(DialogsTextSet.removeMod());
    readonly deleteText = $derived(DialogsTextSet.build().deleteInstance);

    private readonly name: string;
    private readonly api: InstanceDetailApi;
    private readonly navigate: Navigate;
    private readonly registries: () => readonly RegistryView[];
    private readonly clock: () => number;

    constructor(
        name: string,
        api: InstanceDetailApi,
        navigate: Navigate,
        registries: () => readonly RegistryView[],
        clock: () => number = Date.now,
    ) {
        this.name = name;
        this.api = api;
        this.navigate = navigate;
        this.registries = registries;
        this.clock = clock;
    }

    async load(): Promise<void> {
        this.fault = null;
        const marked = this.readDefault();
        try {
            this.instance = await this.api.instanceGet(this.name);
            this.mods = await this.api.modsList(this.name);
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
        await marked;
        this.loaded = true;
        // the tab counts need the lists; a big data folder takes a moment, so the page does not wait for it
        void this.loadData();
    }

    // the choices of the header menu
    async headerAction(itemId: string): Promise<void> {
        if (itemId !== "set-default" && itemId !== "clear-default") return;
        try {
            this.fault = null;
            await this.api.settingsSetDefaultInstance(itemId === "set-default" ? this.name : null);
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
        await this.readDefault();
    }

    // the page is of use without the mark, so a failed read keeps the last one
    private async readDefault(): Promise<void> {
        try {
            this.defaultInstance = (await this.api.settingsGet()).defaultInstance;
        } catch {
            return;
        }
    }

    // the worlds, the packs and the data folder; read on load, on a tab change and after an import
    // It runs beside other actions, so it never clears their fault: it only reports its own.
    async loadData(): Promise<void> {
        try {
            const [worlds, packs, targets] = await Promise.all([
                this.api.instanceWorlds(this.name),
                this.api.instancePacks(this.name),
                this.api.dataTargets(),
            ]);
            this.worlds = worlds;
            this.packs = packs;
            this.target = targets.find((target) => target.instances.includes(this.name)) ?? null;
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
    }

    async setTab(tab: InstanceDetailTab): Promise<void> {
        if (tab !== this.tab) this.query = "";
        this.tab = tab;
        if (tab !== "mods") await this.loadData();
    }

    // after an import job ended: the lists are read again and the tab of what it wrote opens
    async imported(tab: "worlds" | "packs" | null): Promise<void> {
        await this.loadData();
        // a search could hide the new rows
        this.query = "";
        if (tab !== null) this.tab = tab;
    }

    targetId(): string | null {
        return this.target?.id ?? null;
    }

    worldModels(): World[] {
        return this.worlds.map((world) => ImportPresenter.world(world));
    }

    packModels(): Pack[] {
        return this.packs.map((pack) => ImportPresenter.pack(pack));
    }

    // the line under the Worlds and Packs tabs: shared or own data, and the folder
    where(): { text: { label: string; body: string }; folder: string } | undefined {
        if (this.target === null || this.tab === "mods") return undefined;
        return {
            text: ImportTextSet.where(this.target.shared, this.tab, this.others()),
            folder: this.target.folder,
        };
    }

    // what the drop overlay says about where dropped files go
    dropScope(): string | undefined {
        if (this.target === null) return undefined;
        return ImportTextSet.dropScope(this.target.shared, this.others());
    }

    // the folder and size of a world row, for its menu
    world(id: string): { folder: string; bytes: number } | undefined {
        const world = this.worlds.find((entry) => entry.id === id);
        return world === undefined ? undefined : { folder: world.folder, bytes: world.bytes };
    }

    async showFolder(path: string): Promise<void> {
        await this.guard(() => this.api.openPath(path));
    }

    // the other instances on the same data folder
    private others(): string[] {
        return (this.target?.instances ?? []).filter((name) => name !== this.name);
    }

    // worlds: the user folders that hold `minecraftWorlds`; packs: the shared `com.mojang` folder with the pack folders
    async openDataFolder(tab: InstanceDetailTab = "worlds"): Promise<void> {
        const folder = this.target?.folder;
        if (folder === undefined) return;
        const bedrock = `${folder}\\Minecraft Bedrock\\Users`;
        const path = tab === "packs" ? `${bedrock}\\Shared\\games\\com.mojang` : bedrock;
        await this.guard(() => this.api.openPath(path));
    }

    // the mods in the kit's model
    installed(): InstalledMod[] {
        const notes = ModNoteTextSet.build();
        return this.mods.map((view) => ModPresenter.toInstalled(view, this.registries(), notes));
    }

    // the instance in the kit's model, for the header
    header(): Instance | null {
        if (this.instance === null) return null;
        const unknown = { unknownVersion: FirstRunAdoptTextSet.build().adopted.unknownVersion };
        return InstancePresenter.toInstance(this.instance, unknown, this.clock(), this.defaultInstance);
    }

    async toggle(id: string, enabled: boolean): Promise<void> {
        await this.guard(() => this.api.modSetEnabled(this.name, id, enabled));
        await this.load();
    }

    // The AMML row updates AMML; any other row updates its mod. The install screen shows the job.
    async update(id: string): Promise<void> {
        await this.guard(async () => {
            if (id === ModPresenter.AMML_ID) await this.api.ammlUpdate(this.name);
            else await this.api.modsUpdate(this.name, [id]);
            this.navigate("/instances/install");
        });
    }

    // set while the mod manager is older than the installed AMML works with
    managerWarning(): { text: string; action: string } | null {
        const old = this.mods.some((mod) => mod.id === InstanceDetailStore.MANAGER_ID && mod.belowFloor !== null);
        if (!old) return null;
        const notes = ModNoteTextSet.build();
        return { text: notes.managerTooOld, action: notes.updateManager };
    }

    async updateManager(): Promise<void> {
        await this.update(InstanceDetailStore.MANAGER_ID);
    }

    // every mod with an update, then AMML last
    updateAllIds(): string[] {
        const waiting = this.mods.filter((mod) => mod.update === "available");
        const mods = waiting.filter((mod) => mod.id !== ModPresenter.AMML_ID).map((mod) => mod.id);
        const amml = waiting.some((mod) => mod.id === ModPresenter.AMML_ID) ? [ModPresenter.AMML_ID] : [];
        return [...mods, ...amml];
    }

    async updateAll(): Promise<void> {
        const ids = this.updateAllIds();
        if (ids.length === 0) return;
        await this.guard(async () => {
            await this.api.modsUpdate(this.name, ids);
            this.navigate("/instances/install");
        });
    }

    add(): void {
        this.navigate(`/instances/${encodeURIComponent(this.name)}/add`);
    }

    back(): void {
        this.navigate("/instances");
    }

    async menuAction(id: string, itemId: string): Promise<void> {
        const mod = this.mods.find((held) => held.id === id);
        if (!mod || this.instance === null) return;
        if (itemId === "folder") {
            const side = mod.enabled ? "amml" : "amml-disabled";
            await this.guard(() => this.api.openPath(`${this.instance?.folder}\\mods\\${side}\\${id.replace("/", "\\")}`));
        } else if (itemId === "remove") {
            this.pendingRemove = mod;
        }
    }

    async confirmRemove(): Promise<void> {
        const mod = this.pendingRemove;
        if (!mod) return;
        this.pendingRemove = null;
        await this.guard(() => this.api.modRemove(this.name, mod.id));
        await this.load();
    }

    cancelRemove(): void {
        this.pendingRemove = null;
    }

    async launch(): Promise<void> {
        await this.guard(() => this.api.instanceLaunch(this.name));
        await this.load();
    }

    async openFolder(): Promise<void> {
        if (this.instance) await this.guard(() => this.api.openPath(this.instance?.folder ?? ""));
    }

    askDelete(): void {
        this.pendingDelete = true;
    }

    cancelDelete(): void {
        this.pendingDelete = false;
    }

    // the folder goes only after this call, with the instance name as the confirmation text
    async confirmDelete(): Promise<void> {
        this.pendingDelete = false;
        let deleted = false;
        await this.guard(async () => {
            await this.api.instanceDelete(this.name, this.name);
            deleted = true;
        });
        if (deleted) this.navigate("/instances");
    }

    private async guard(work: () => Promise<unknown>): Promise<void> {
        try {
            this.fault = null;
            await work();
        } catch (error) {
            this.fault = ApiFault.of(error);
        }
    }
}
