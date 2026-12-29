import { describe, expect, it, vi } from "vitest";
import { ApiFault } from "#lib/api/ApiFault.ts";
import type { AboutView } from "#lib/bindings/AboutView.ts";
import type { RegistryView } from "#lib/bindings/RegistryView.ts";
import { SettingsStore, type SettingsApi } from "#lib/stores/SettingsStore.svelte.ts";
import { FakeRegistryEvents } from "../support/FakeRegistryEvents.ts";
import { Samples } from "../support/Samples.ts";

const registry = (id: string, official = false): RegistryView => ({
    id,
    base: `https://${id}/`,
    name: id,
    official,
    status: "ok",
    modCount: 3,
    fetched: 0,
});

const about: AboutView = {
    launcherVersion: "0.1.0",
    builtOn: "2026-11-02",
    windowsVersion: "10.0.26300.7171",
    storePackage: "Microsoft.MinecraftUWP_1",
    storeVersion: "1.26.60.5",
    developerMode: true,
    registry: registry("official", true),
    logsDir: "C:\\Users\\me\\AppData\\Local\\amml\\launcher\\logs",
};

const deck = (enabled: boolean, pairing = "deck-pairing") => ({
    enabled,
    url: "ws://127.0.0.1:28250/controls",
    pairing: enabled ? pairing : null,
});

function api(overrides: Partial<SettingsApi> = {}): SettingsApi {
    return {
        settingsGet: vi.fn(async () => ({
            preview: false,
                        dataDir: "C:\\d",
            logsDir: "C:\\Users\\me\\AppData\\Local\\amml\\launcher\\logs",
            earlyAmml: false,
            defaultInstance: null,
        })),
        settingsSetPreview: vi.fn(async () => {}),
        settingsSetEarlyAmml: vi.fn(async () => {}),
        analyticsGet: vi.fn(async () => true),
        analyticsSet: vi.fn(async () => {}),
        registriesGet: vi.fn(async () => [registry("official", true), registry("friends")]),
        registriesRefresh: vi.fn(async () => [registry("official", true), registry("friends")]),
        registryAdd: vi.fn(async () => {}),
        registryRemove: vi.fn(async () => {}),
        instancesList: vi.fn(async () => []),
        settingsCopyPreview: vi.fn(async () => ({ copied: [], notCopied: [] })),
        settingsCopy: vi.fn(async () => 1),
        versionsOnDisk: vi.fn(async () => [Samples.version("1.26.60.05", "release", "installed")]),
        versionsList: vi.fn(async () => [Samples.version("1.26.60.05", "release")]),
        versionRemove: vi.fn(async () => true),
        dataOverview: vi.fn(async () => ({
            folder: "C:\\d\\Minecraft Bedrock",
            worlds: 2,
            resourcePacks: 1,
            behaviorPacks: 0,
            bytes: 5,
            locations: [{ instance: "play", mode: "shared" as const, folder: null }],
            sources: [{ id: "appdata", label: "appdata", path: "C:\\a", worldCount: 3, modified: null }],
        })),
        worldsCopy: vi.fn(async () => 5),
        downloadsGet: vi.fn(async () => ({ folder: "C:\\dl", used: 100, files: [] })),
        downloadRemove: vi.fn(async () => {}),
        downloadsRemoveUnfinished: vi.fn(async () => 0),
        aboutGet: vi.fn(async () => about),
        hubStatus: vi.fn(async () => ({ url: "http://127.0.0.1:28250/mcp", role: "hub" })),
        agentsStatus: vi.fn(async () => ({ enabled: false, hubUrl: "http://127.0.0.1:28250/mcp", pairingCommand: null, pairingJson: null })),
        agentsSetEnabled: vi.fn(async (on: boolean) => ({
            enabled: on,
            hubUrl: "http://127.0.0.1:28250/mcp",
            pairingCommand: on ? "pair-command" : null,
            pairingJson: on ? "pair-json" : null,
        })),
        agentsRotate: vi.fn(async () => ({
            enabled: true,
            hubUrl: "http://127.0.0.1:28250/mcp",
            pairingCommand: "rotated-command",
            pairingJson: "rotated-json",
        })),
        controlsStatus: vi.fn(async () => deck(false)),
        controlsSetEnabled: vi.fn(async (on: boolean) => deck(on)),
        controlsRotate: vi.fn(async () => deck(true, "rotated")),
        settingsSetDefaultInstance: vi.fn(async () => {}),
        updateCheck: vi.fn(async () => null),
        updateInstall: vi.fn(async () => {}),
        openPath: vi.fn(async () => {}),
        openUrl: vi.fn(async () => {}),
        ...overrides,
    };
}

// the time the stores see; a test moves it
let now = 4 * 60_000;

function store(
    overrides: Partial<SettingsApi> = {},
    navigate = vi.fn(),
    say = vi.fn(),
    copy = vi.fn(async () => {}),
    events = new FakeRegistryEvents(),
) {
    return new SettingsStore(api(overrides), navigate, copy, say, events, () => now);
}

describe("SettingsStore", () => {
    it("open registries reads the stored registries and follows the event", async () => {
        const registriesRefresh = vi.fn(async () => []);
        const events = new FakeRegistryEvents();
        const settings = store({ registriesRefresh }, vi.fn(), vi.fn(), vi.fn(async () => {}), events);

        await settings.open("registries");
        await settings.open("registries");

        expect(registriesRefresh).not.toHaveBeenCalled();
        expect(settings.registries).toHaveLength(2);
        expect(events.listeners).toBe(1);
        events.emit([registry("official", true)]);
        expect(settings.registries).toHaveLength(1);
        settings.stopWatching();
        expect(events.listeners).toBe(0);
    });

    it("sends an unknown section to registries", async () => {
        const settings = store();

        await settings.open("nonsense");
        expect(settings.section).toBe("registries");
        await settings.open(undefined);
        expect(settings.section).toBe("registries");
        await settings.open("downloads");
        expect(settings.section).toBe("downloads");
        expect(SettingsStore.sectionOf("about")).toBe("about");
    });

    it("keeps the add dialog open with the problem when the URL is refused", async () => {
        const refused = { kind: "operation-failed" as const, code: "https://x/ is not a registry", values: {}, restored: false };
        const registryAdd = vi.fn(async () => {
            throw new ApiFault(refused);
        });
        const settings = store({ registryAdd });
        await settings.open("registries");

        settings.openAdd();
        await settings.add("https://x/");

        expect(settings.addOpen).toBe(true);
        expect(settings.addProblem).toBe("That did not work.");
        settings.setAddValue("https://y/");
        expect(settings.addProblem).toBeUndefined();
    });

    it("closes the add dialog and lists the registries again when the URL is accepted", async () => {
        const registriesRefresh = vi.fn(async () => [registry("official", true)]);
        const settings = store({ registriesRefresh });
        await settings.open("registries");
        settings.openAdd();

        await settings.add("https://z/");

        expect(settings.addOpen).toBe(false);
        expect(registriesRefresh).toHaveBeenCalledTimes(1);
    });

    it("removes a registry by its row id and never the official one", async () => {
        const registryRemove = vi.fn(async () => {});
        const settings = store({ registryRemove });
        await settings.open("registries");

        await settings.removeRegistry("official");
        await settings.removeRegistry("friends");

        expect(registryRemove).toHaveBeenCalledExactlyOnceWith("https://friends/");
    });

    it("removes a version only after the confirmation", async () => {
        const versionRemove = vi.fn(async () => true);
        const settings = store({ versionRemove });
        await settings.open("versions");

        settings.askRemoveVersion("1.26.60.05");
        expect(versionRemove).not.toHaveBeenCalled();
        settings.cancelRemoveVersion();
        await settings.confirmRemoveVersion();
        expect(versionRemove).not.toHaveBeenCalled();

        settings.askRemoveVersion("1.26.60.05");
        await settings.confirmRemoveVersion();
        expect(versionRemove).toHaveBeenCalledExactlyOnceWith("1.26.60.05");
        expect(settings.pendingVersion).toBeNull();
    });

    it("counts the versions of both channels and shows the folder of the versions", async () => {
        now = 1_000;
        const settings = store();
        await settings.open("versions");
        now = 1_000 + 4 * 60_000;

        expect(settings.releaseCount).toBe(1);
        expect(settings.previewCount).toBe(1);
        expect(settings.versionsFetched()).toBe("4 min ago");
        expect(settings.versionsFolder()).toBe("%LOCALAPPDATA%\\amml\\versions");
        expect(settings.gameVersions().map((held) => held.state)).toEqual(["installed"]);
    });

    it("shows the installed versions when the lists cannot be read", async () => {
        const settings = store({
            versionsList: vi.fn(async () => {
                throw new ApiFault({ kind: "busy", code: null, values: {}, restored: false });
            }),
        });

        await settings.open("versions");

        expect(settings.gameVersions()).toHaveLength(1);
        expect(settings.releaseCount).toBe(0);
        expect(settings.versionsFetched()).toBe("never");
    });

    it("turns the preview switch through the bridge and reads the settings again", async () => {
        const settingsSetPreview = vi.fn(async () => {});
        const settingsGet = vi.fn(async () => ({
            preview: true,
            dataDir: "d",
            logsDir: "C:\\l\\launcher\\logs",
            earlyAmml: false,
            defaultInstance: null,
        }));
        const settings = store({ settingsSetPreview, settingsGet });
        await settings.open("versions");

        await settings.setPreview(true);

        expect(settingsSetPreview).toHaveBeenCalledWith(true);
        expect(settings.settings?.preview).toBe(true);
    });

    it("turns early releases on, reads the settings again and refreshes the registries", async () => {
        let stored = false;
        const settingsSetEarlyAmml = vi.fn(async (on: boolean) => {
            stored = on;
        });
        const settingsGet = vi.fn(async () => ({ preview: false, dataDir: "d", logsDir: "l", earlyAmml: stored, defaultInstance: null }));
        const registriesRefresh = vi.fn(async () => [registry("official", true)]);
        const settings = store({ settingsSetEarlyAmml, settingsGet, registriesRefresh });
        await settings.open("registries");

        await settings.setEarlyAmml(true);

        expect(settingsSetEarlyAmml).toHaveBeenCalledExactlyOnceWith(true);
        expect(settings.settings?.earlyAmml).toBe(true);
        expect(registriesRefresh).toHaveBeenCalledTimes(1);
        expect(settings.registries).toHaveLength(1);
        expect(settings.fault).toBeNull();
    });

    it("leaves early releases off and shows the fault when the launcher is busy", async () => {
        const settingsSetEarlyAmml = vi.fn(async () => {
            throw new ApiFault({ kind: "busy", code: null, values: {}, restored: false });
        });
        const registriesRefresh = vi.fn(async () => []);
        const settings = store({ settingsSetEarlyAmml, registriesRefresh });
        await settings.open("registries");

        await settings.setEarlyAmml(true);

        expect(settings.settings?.earlyAmml).toBe(false);
        expect(settings.fault?.kind).toBe("busy");
        expect(registriesRefresh).not.toHaveBeenCalled();
    });

    it("setAnalytics calls the api", async () => {
        const analyticsSet = vi.fn(async () => {});
        const settings = store({ analyticsSet });

        await settings.setAnalytics(false);

        expect(analyticsSet).toHaveBeenCalledWith(false);
        expect(settings.analytics).toBe(false);
        expect(settings.fault).toBeNull();
    });

    it("setAnalytics restores on failure", async () => {
        const analyticsSet = vi.fn(async () => {
            throw new Error("no");
        });
        const analyticsGet = vi.fn(async () => false);
        const settings = store({ analyticsSet, analyticsGet });

        await settings.setAnalytics(false);

        expect(settings.analytics).toBe(false);
    });

    it("setAnalytics keeps the old value when the state cannot be read", async () => {
        const analyticsSet = vi.fn(async () => {
            throw new Error("no");
        });
        const analyticsGet = vi.fn(async () => {
            throw new Error("no");
        });
        const settings = store({ analyticsSet, analyticsGet });

        await settings.setAnalytics(false);

        expect(settings.analytics).toBe(true);
    });

    it("loads the analytics switch with the about page", async () => {
        const settings = store({ analyticsGet: vi.fn(async () => false) });

        await settings.open("about");

        expect(settings.analytics).toBe(false);
    });

    it("walks the copy wizard and loads the review on the last step", async () => {
        const settingsCopyPreview = vi.fn(async () => ({
            copied: [{ id: "@a/x", name: "X", parts: ["config"], bytes: 10 }],
            notCopied: [{ id: "@a/y", name: "@a/y", reason: "notInTarget" as const, detail: null }],
        }));
        const instancesList = vi.fn(async () => [
            Samples.instance("old"),
            Samples.instance("new"),
            Samples.instance("busy", { runningSince: 1 }),
        ]);
        const settings = store({ settingsCopyPreview, instancesList });
        await settings.open("shared");

        await settings.openCopyWizard();
        expect(settings.copyOpen).toBe(true);
        expect(settings.copyOptions().find((option) => option.id === "busy")?.disabled).toBe(true);
        expect(settings.copyOptions().find((option) => option.id === "busy")?.meta).toBe("Running");
        expect(settings.copyOptions().find((option) => option.id === "old")?.detail).toMatch(/^1\.26\.60\.05 · \d+ mods?$/);
        settings.setCopySource("busy");
        expect(settings.copyFrom).toBeNull();
        settings.setCopySource("old");
        await settings.copyNext();
        expect(settings.copyStep).toBe(2);
        settings.setCopyTarget("new");
        await settings.copyNext();

        expect(settings.copyStep).toBe(3);
        expect(settingsCopyPreview).toHaveBeenCalledWith("old", "new");
        expect(settings.copyPreview?.copied[0]?.name).toBe("X");
        expect(settings.copyPreview?.notCopied[0]).toEqual({ id: "@a/y", name: "@a/y", reason: "notInTarget" });
        settings.copyBack();
        expect(settings.copyStep).toBe(2);
    });

    it("goes back to the target step with the fault when the review cannot be read", async () => {
        const settingsCopyPreview = vi.fn(async () => Promise.reject(new Error("gone")));
        const settingsCopy = vi.fn(async () => 7);
        const instancesList = vi.fn(async () => [Samples.instance("old"), Samples.instance("new")]);
        const settings = store({ settingsCopyPreview, settingsCopy, instancesList });
        await settings.open("shared");
        await settings.openCopyWizard();
        settings.setCopySource("old");
        await settings.copyNext();
        settings.setCopyTarget("new");

        await settings.copyNext();
        await settings.copySettings();

        expect(settings.copyStep).toBe(2);
        expect(settings.fault).not.toBeNull();
        expect(settingsCopy).not.toHaveBeenCalled();
    });

    it("starts the settings copy job and opens the install screen", async () => {
        const settingsCopy = vi.fn(async () => 7);
        const navigate = vi.fn();
        const settingsCopyPreview = vi.fn(async () => ({
            copied: [{ id: "@a/x", name: "X", parts: ["config"], bytes: 10 }],
            notCopied: [],
        }));
        const settings = store({ settingsCopy, settingsCopyPreview, instancesList: vi.fn(async () => [Samples.instance("old"), Samples.instance("new")]) }, navigate);
        await settings.open("shared");
        await settings.openCopyWizard();
        settings.setCopySource("old");
        await settings.copyNext();
        settings.setCopyTarget("new");
        await settings.copyNext();

        await settings.copySettings();

        expect(settingsCopy).toHaveBeenCalledExactlyOnceWith("old", "new");
        expect(settings.copyOpen).toBe(false);
        expect(navigate).toHaveBeenCalledWith("/instances/install");
    });

    it("copies the world sources job to the install screen", async () => {
        const worldsCopy = vi.fn(async () => 5);
        const navigate = vi.fn();
        const settings = store({ worldsCopy }, navigate);
        await settings.open("shared");

        await settings.copyWorlds("appdata");

        expect(worldsCopy).toHaveBeenCalledWith("appdata");
        expect(navigate).toHaveBeenCalledWith("/instances/install");
        expect(settings.worldSources()[0]?.name).toBe("Minecraft (without AMML)");
        expect(settings.stats()?.worlds).toBe(2);
    });

    it("opens web links with the system and folders as folders, and says the report was copied", async () => {
        const openUrl = vi.fn(async () => {});
        const openPath = vi.fn(async () => {});
        const say = vi.fn();
        const copy = vi.fn(async () => {});
        const settings = store({ openUrl, openPath }, vi.fn(), say, copy);
        await settings.open("about");

        await settings.openLink("https://github.com/Alaydriem");
        await settings.openLink(about.logsDir);
        await settings.copyReport("the report");

        expect(openUrl).toHaveBeenCalledExactlyOnceWith("https://github.com/Alaydriem");
        expect(openPath).toHaveBeenCalledExactlyOnceWith(about.logsDir);
        expect(copy).toHaveBeenCalledWith("the report");
        expect(say).toHaveBeenCalledWith("Report copied");
        expect(settings.platform()).toBe("Windows x64");
        const lines = settings.report();
        expect(lines.map((line) => line.id)).toEqual(["windows", "store", "devMode", "registry", "logs", "hub"]);
        expect(lines.find((line) => line.id === "windows")?.value).toBe("Windows 10.0.26300.7171");
        expect(lines.find((line) => line.id === "devMode")?.value).toBe("On");
        expect(lines.find((line) => line.id === "logs")?.href).toBe(about.logsDir);
        expect(lines.find((line) => line.id === "hub")?.value).toBe("http://127.0.0.1:28250/mcp");
    });

    it("reads agent access when the agents page opens and shows what a change answers", async () => {
        const settings = store();
        await settings.open("agents");
        expect(settings.agents?.enabled).toBe(false);

        await settings.setAgentsEnabled(true);
        expect(settings.agents?.pairingCommand).toBe("pair-command");

        await settings.rotateAgents();
        expect(settings.agents?.pairingJson).toBe("rotated-json");
    });

    it("draws the agents switch as off when the status cannot be read", async () => {
        const settings = store({ agentsStatus: vi.fn(async () => Promise.reject(new Error("unreadable"))) });

        await settings.open("agents");

        expect(settings.agents?.enabled).toBe(false);
        expect(settings.fault).toBeNull();
    });

    it("keeps the switch where it was when the change is refused", async () => {
        const settings = store({ agentsSetEnabled: vi.fn(async () => Promise.reject(new Error("no"))) });
        await settings.open("agents");

        await settings.setAgentsEnabled(true);

        expect(settings.agents?.enabled).toBe(false);
        expect(settings.fault).not.toBeNull();
    });

    it("copies the pairing text to the clipboard and only says it was copied", async () => {
        const say = vi.fn();
        const copy = vi.fn(async () => {});
        const settings = store({}, vi.fn(), say, copy);

        await settings.copyPairing("pair-command");

        expect(copy).toHaveBeenCalledExactlyOnceWith("pair-command");
        expect(say).toHaveBeenCalledExactlyOnceWith("Pairing text copied");
    });

    it("reads access, the instances and the default when the Stream Deck page opens", async () => {
        const settings = store({ instancesList: vi.fn(async () => [Samples.instance("play")]) });

        await settings.open("streamdeck");
        expect(settings.streamDeck?.enabled).toBe(false);
        expect(settings.instanceNames).toEqual(["play"]);

        await settings.setStreamDeckEnabled(true);
        expect(settings.streamDeck?.pairing).toBe("deck-pairing");
        await settings.rotateStreamDeck();
        expect(settings.streamDeck?.pairing).toBe("rotated");
    });

    it("saves the default instance and shows what the settings then say", async () => {
        let saved: string | null = null;
        const settingsSetDefaultInstance = vi.fn(async (name: string | null) => {
            saved = name;
        });
        const settingsGet = vi.fn(async () => ({
            preview: false,
            dataDir: "d",
            logsDir: "l",
            earlyAmml: false,
            defaultInstance: saved,
        }));
        const settings = store({ settingsSetDefaultInstance, settingsGet });
        await settings.open("streamdeck");

        await settings.setDefaultInstance("play");
        expect(settings.settings?.defaultInstance).toBe("play");
        await settings.setDefaultInstance(null);
        expect(settings.settings?.defaultInstance).toBeNull();
    });

    it("draws the Stream Deck switch as off when the status cannot be read", async () => {
        const settings = store({ controlsStatus: vi.fn(async () => Promise.reject(new Error("unreadable"))) });

        await settings.open("streamdeck");

        expect(settings.streamDeck?.enabled).toBe(false);
    });

    it("opens the agents page from the hub line of the report", async () => {
        const navigate = vi.fn();
        const openPath = vi.fn(async () => {});
        const settings = store({ openPath }, navigate);
        await settings.open("about");

        const href = settings.report().find((line) => line.id === "hub")?.href;
        await settings.openLink(href ?? "");

        expect(navigate).toHaveBeenCalledWith("/settings/agents");
        expect(openPath).not.toHaveBeenCalled();
    });

    it("shows the hub line as not connected when the node is off or the call is refused", async () => {
        const off = store({ hubStatus: vi.fn(async () => ({ url: "http://127.0.0.1:28250/mcp", role: "off" })) });
        await off.open("about");
        const refused = store({ hubStatus: vi.fn(async () => Promise.reject(new Error("no"))) });
        await refused.open("about");

        expect(off.report().find((line) => line.id === "hub")?.value).toBe("not connected");
        expect(refused.report().find((line) => line.id === "hub")?.value).toBe("not connected");
    });

    it("holds an update only when the check returns one, and checks once per About load", async () => {
        const found = { version: "26.63.5", installs: true, page: "https://github.com/alaydriem/amml/releases/tag/26.63.5" };
        const updateCheck = vi.fn(async () => found);
        const settings = store({ updateCheck });

        await settings.open("about");

        expect(updateCheck).toHaveBeenCalledTimes(1);
        expect(settings.update).toEqual(found);
        const none = store({ updateCheck: vi.fn(async () => null) });
        await none.open("about");
        expect(none.update).toBeNull();
    });

    it("shows no update and no fault when the check is refused", async () => {
        const settings = store({
            updateCheck: vi.fn(async () => {
                throw new Error("offline");
            }),
        });

        await settings.open("about");

        expect(settings.update).toBeNull();
        expect(settings.fault).toBeNull();
        expect(settings.about).not.toBeNull();
    });

    it("does not check for an update on the other pages", async () => {
        const updateCheck = vi.fn(async () => null);
        const settings = store({ updateCheck });

        await settings.open("registries");

        expect(updateCheck).not.toHaveBeenCalled();
    });

    it("installs the update through the api", async () => {
        const updateInstall = vi.fn(async () => {});
        const settings = store({ updateInstall });

        await settings.installUpdate();

        expect(updateInstall).toHaveBeenCalledTimes(1);
    });
});
