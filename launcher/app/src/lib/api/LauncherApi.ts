import { invoke } from "@tauri-apps/api/core";
import type { AgentAccessView } from "#lib/api/AgentAccessView.ts";
import type { ControlsAccessView } from "#lib/api/ControlsAccessView.ts";
import type { HubStatus } from "#lib/api/HubStatus.ts";
import type { AboutView } from "#lib/bindings/AboutView.ts";
import type { LauncherUpdateView } from "#lib/bindings/LauncherUpdateView.ts";
import type { AdoptCandidatesView } from "#lib/bindings/AdoptCandidatesView.ts";
import type { CardView } from "#lib/bindings/CardView.ts";
import type { CatalogLayoutView } from "#lib/bindings/CatalogLayoutView.ts";
import type { CatalogSortView } from "#lib/bindings/CatalogSortView.ts";
import type { ChannelView } from "#lib/bindings/ChannelView.ts";
import type { CheckView } from "#lib/bindings/CheckView.ts";
import type { DataOverviewView } from "#lib/bindings/DataOverviewView.ts";
import type { DataTargetView } from "#lib/bindings/DataTargetView.ts";
import type { DownloadsView } from "#lib/bindings/DownloadsView.ts";
import type { ExportDefaultView } from "#lib/bindings/ExportDefaultView.ts";
import type { FaultView } from "#lib/bindings/FaultView.ts";
import type { ImportReviewView } from "#lib/bindings/ImportReviewView.ts";
import type { InstanceView } from "#lib/bindings/InstanceView.ts";
import type { JobSnapshot } from "#lib/bindings/JobSnapshot.ts";
import type { ModDetailView } from "#lib/bindings/ModDetailView.ts";
import type { ModView } from "#lib/bindings/ModView.ts";
import type { NameProblemView } from "#lib/bindings/NameProblemView.ts";
import type { NewInstanceModView } from "#lib/bindings/NewInstanceModView.ts";
import type { PackView } from "#lib/bindings/PackView.ts";
import type { RegistryView } from "#lib/bindings/RegistryView.ts";
import type { SearchGroupView } from "#lib/bindings/SearchGroupView.ts";
import type { SettingsCopyPreviewView } from "#lib/bindings/SettingsCopyPreviewView.ts";
import type { SettingsView } from "#lib/bindings/SettingsView.ts";
import type { SetupView } from "#lib/bindings/SetupView.ts";
import type { UrlCheckView } from "#lib/bindings/UrlCheckView.ts";
import type { VersionView } from "#lib/bindings/VersionView.ts";
import type { WorldView } from "#lib/bindings/WorldView.ts";
import type { LanguagePack } from "#lib/i18n/index.ts";
import { ApiFault } from "./ApiFault.ts";

// Every call the window makes into the launcher: one static method per Tauri command. A failed call throws an
// `ApiFault` that holds the bridge's fault.
export class LauncherApi {
    static i18nLocales(): Promise<string[]> {
        return LauncherApi.call("i18n_locales");
    }

    static i18nLoad(requested: string): Promise<LanguagePack | null> {
        return LauncherApi.call("i18n_load", { requested });
    }

    static instancesList(): Promise<InstanceView[]> {
        return LauncherApi.call("instances_list");
    }

    static instanceGet(name: string): Promise<InstanceView> {
        return LauncherApi.call("instance_get", { name });
    }

    static instanceCreate(
        name: string,
        game: string,
        preview: boolean,
        ownData: boolean,
        mods: string[],
        copyFrom: string | null,
    ): Promise<number> {
        return LauncherApi.call("instance_create", { name, game, preview, ownData, mods, copyFrom });
    }

    static settingsCopyPreview(from: string, to: string): Promise<SettingsCopyPreviewView> {
        return LauncherApi.call("settings_copy_preview", { from, to });
    }

    static settingsCopy(from: string, to: string): Promise<number> {
        return LauncherApi.call("settings_copy", { from, to });
    }

    static dataTargets(): Promise<DataTargetView[]> {
        return LauncherApi.call("data_targets");
    }

    static instanceWorlds(name: string): Promise<WorldView[]> {
        return LauncherApi.call("instance_worlds", { name });
    }

    static instancePacks(name: string): Promise<PackView[]> {
        return LauncherApi.call("instance_packs", { name });
    }

    static importReview(files: string[], target: string): Promise<ImportReviewView> {
        return LauncherApi.call("import_review", { files, target });
    }

    static importStart(files: string[], target: string): Promise<number> {
        return LauncherApi.call("import_start", { files, target });
    }

    static exportDefault(instance: string, folder: string): Promise<ExportDefaultView> {
        return LauncherApi.call("export_default", { instance, folder });
    }

    // the save dialog; null when the player cancels
    static exportPickPath(fileName: string, folder: string, extension: string): Promise<string | null> {
        return LauncherApi.call("export_pick_path", { fileName, folder, extension });
    }

    static exportStart(instance: string, folder: string, dest: string): Promise<number> {
        return LauncherApi.call("export_start", { instance, folder, dest });
    }

    static importPickFiles(): Promise<string[]> {
        return LauncherApi.call("import_pick_files");
    }

    static importInboxTake(): Promise<string[]> {
        return LauncherApi.call("import_inbox_take");
    }

    static newInstanceMods(game: string): Promise<NewInstanceModView[]> {
        return LauncherApi.call("new_instance_mods", { game });
    }

    static instanceDelete(name: string, confirm: string): Promise<void> {
        return LauncherApi.call("instance_delete", { name, confirm });
    }

    static instanceLaunch(name: string): Promise<void> {
        return LauncherApi.call("instance_launch", { name });
    }

    static modsList(name: string): Promise<ModView[]> {
        return LauncherApi.call("mods_list", { name });
    }

    static modSetEnabled(name: string, id: string, enabled: boolean): Promise<void> {
        return LauncherApi.call("mod_set_enabled", { name, id, enabled });
    }

    static modRemove(name: string, id: string): Promise<void> {
        return LauncherApi.call("mod_remove", { name, id });
    }

    static modsInstall(name: string, ids: string[]): Promise<number> {
        return LauncherApi.call("mods_install", { name, ids });
    }

    static modsUpdate(name: string, ids: string[]): Promise<number> {
        return LauncherApi.call("mods_update", { name, ids });
    }

    static ammlUpdate(name: string): Promise<number> {
        return LauncherApi.call("amml_update", { name });
    }

    static urlInspect(name: string, url: string): Promise<UrlCheckView> {
        return LauncherApi.call("url_inspect", { name, url });
    }

    static urlInstall(name: string, url: string, consent: boolean): Promise<number> {
        return LauncherApi.call("url_install", { name, url, consent });
    }

    static catalogLayout(name: string, registryId: string): Promise<CatalogLayoutView> {
        return LauncherApi.call("catalog_layout", { name, registryId });
    }

    static catalogPage(name: string, registryId: string, page: number): Promise<CardView[]> {
        return LauncherApi.call("catalog_page", { name, registryId, page });
    }

    static catalogSearch(name: string, query: string): Promise<SearchGroupView[]> {
        return LauncherApi.call("catalog_search", { name, query });
    }

    static catalogSorted(name: string, registryId: string, sort: CatalogSortView): Promise<CardView[] | null> {
        return LauncherApi.call("catalog_sorted", { name, registryId, sort });
    }

    static catalogDetail(name: string, registryId: string, id: string): Promise<ModDetailView> {
        return LauncherApi.call("catalog_detail", { name, registryId, id });
    }

    static registriesGet(): Promise<RegistryView[]> {
        return LauncherApi.call("registries_get");
    }

    static registriesRefresh(): Promise<RegistryView[]> {
        return LauncherApi.call("registries_refresh");
    }

    static registryAdd(url: string): Promise<void> {
        return LauncherApi.call("registry_add", { url });
    }

    static registryRemove(base: string): Promise<void> {
        return LauncherApi.call("registry_remove", { base });
    }

    static versionsList(channel: ChannelView): Promise<VersionView[]> {
        return LauncherApi.call("versions_list", { channel });
    }

    static versionsOnDisk(): Promise<VersionView[]> {
        return LauncherApi.call("versions_on_disk");
    }

    static versionRemove(version: string): Promise<boolean> {
        return LauncherApi.call("version_remove", { version });
    }

    static checksRun(): Promise<CheckView[]> {
        return LauncherApi.call("checks_run");
    }

    static gameInputInstall(): Promise<number> {
        return LauncherApi.call("game_input_install");
    }

    static setupGet(): Promise<SetupView> {
        return LauncherApi.call("setup_get");
    }

    static adoptCandidates(): Promise<AdoptCandidatesView> {
        return LauncherApi.call("adopt_candidates");
    }

    static setupRun(source: string): Promise<number> {
        return LauncherApi.call("setup_run", { source });
    }

    static dataOverview(): Promise<DataOverviewView> {
        return LauncherApi.call("data_overview");
    }

    static worldsCopy(source: string): Promise<number> {
        return LauncherApi.call("worlds_copy", { source });
    }

    static downloadsGet(): Promise<DownloadsView> {
        return LauncherApi.call("downloads_get");
    }

    static downloadRemove(id: string): Promise<void> {
        return LauncherApi.call("download_remove", { id });
    }

    static downloadsRemoveUnfinished(): Promise<number> {
        return LauncherApi.call("downloads_remove_unfinished");
    }

    static settingsGet(): Promise<SettingsView> {
        return LauncherApi.call("settings_get");
    }

    static settingsSetPreview(on: boolean): Promise<void> {
        return LauncherApi.call("settings_set_preview", { on });
    }

    static settingsSetEarlyAmml(on: boolean): Promise<void> {
        return LauncherApi.call("settings_set_early_amml", { on });
    }

    // `null` clears the default instance
    static settingsSetDefaultInstance(name: string | null): Promise<void> {
        return LauncherApi.call("settings_set_default_instance", { name });
    }

    static analyticsGet(): Promise<boolean> {
        return LauncherApi.call("analytics_get");
    }

    static analyticsSet(on: boolean): Promise<void> {
        return LauncherApi.call("analytics_set", { on });
    }

    static usagePage(route: string, locale: string): Promise<void> {
        return LauncherApi.call("usage_page", { route, locale });
    }

    static jobGet(): Promise<JobSnapshot | null> {
        return LauncherApi.call("job_get");
    }

    static jobCancel(): Promise<void> {
        return LauncherApi.call("job_cancel");
    }

    static jobRetry(): Promise<number> {
        return LauncherApi.call("job_retry");
    }

    static jobRetryDeveloperMode(): Promise<number> {
        return LauncherApi.call("job_retry_developer_mode");
    }

    static aboutGet(): Promise<AboutView> {
        return LauncherApi.call("about_get");
    }

    static agentsStatus(): Promise<AgentAccessView> {
        return LauncherApi.call("agents_status");
    }

    static agentsSetEnabled(on: boolean): Promise<AgentAccessView> {
        return LauncherApi.call("agents_set_enabled", { on });
    }

    static agentsRotate(): Promise<AgentAccessView> {
        return LauncherApi.call("agents_rotate");
    }

    static controlsStatus(): Promise<ControlsAccessView> {
        return LauncherApi.call("controls_status");
    }

    static controlsSetEnabled(on: boolean): Promise<ControlsAccessView> {
        return LauncherApi.call("controls_set_enabled", { on });
    }

    static controlsRotate(): Promise<ControlsAccessView> {
        return LauncherApi.call("controls_rotate");
    }

    static hubStatus(): Promise<HubStatus> {
        return LauncherApi.call("hub_status");
    }

    static nameProblem(name: string): Promise<NameProblemView | null> {
        return LauncherApi.call("name_problem", { name });
    }

    static launchFaultTake(): Promise<FaultView | null> {
        return LauncherApi.call("launch_fault_take");
    }

    static startupFault(): Promise<FaultView | null> {
        return LauncherApi.call("startup_fault");
    }

    static openPath(path: string): Promise<void> {
        return LauncherApi.call("open_path", { path });
    }

    static openUrl(url: string): Promise<void> {
        return LauncherApi.call("open_url", { url });
    }

    static updateCheck(): Promise<LauncherUpdateView | null> {
        return LauncherApi.call("update_check");
    }

    static updateInstall(): Promise<void> {
        return LauncherApi.call("update_install");
    }

    private static async call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
        try {
            return await invoke<T>(command, args);
        } catch (error) {
            throw new ApiFault(ApiFault.of(error));
        }
    }
}
