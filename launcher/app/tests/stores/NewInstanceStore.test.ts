import { describe, expect, it, vi } from "vitest";
import { NewInstanceStore, type NewInstanceApi } from "#lib/stores/NewInstanceStore.svelte.ts";
import type { ModView } from "#lib/bindings/ModView.ts";
import type { VersionView } from "#lib/bindings/VersionView.ts";
import { Samples } from "../support/Samples.ts";

function api(overrides: Partial<NewInstanceApi> = {}): NewInstanceApi {
    return {
        versionsList: vi.fn(async (channel) =>
            channel === "release"
                ? [Samples.version("1.21.0.03", "release", "unsupported"), Samples.version("1.26.60.05", "release")]
                : [Samples.version("1.26.70.20", "preview")],
        ),
        settingsGet: vi.fn(async () => ({ preview: false, dataDir: "d", logsDir: "l", earlyAmml: false, defaultInstance: null })),
        instancesList: vi.fn(async () => [Samples.instance("taken")]),
        nameProblem: vi.fn(async () => null),
        instanceCreate: vi.fn(async () => 5),
        newInstanceMods: vi.fn(async () => [
            Samples.newInstanceMod("@amml/modmanager", true),
            Samples.newInstanceMod("@a/one", false),
            Samples.newInstanceMod("@a/extra", false, null, true),
            Samples.newInstanceMod("@a/new", false, { version: "26.62.0", game: null }),
        ]),
        modsList: vi.fn(async () => []),
        ...overrides,
    };
}

describe("NewInstanceStore", () => {
    it("hides the preview channel unless preview builds are on", async () => {
        const off = new NewInstanceStore(api(), vi.fn());
        await off.load();
        expect(off.channels()).toEqual(["release"]);
        await off.setChannel("preview");
        expect(off.channel).toBe("release");

        const on = new NewInstanceStore(
            api({ settingsGet: vi.fn(async () => ({ preview: true, dataDir: "d", logsDir: "l", earlyAmml: false, defaultInstance: null })) }),
            vi.fn(),
        );
        await on.load();
        expect(on.channels()).toEqual(["release", "preview"]);
        await on.setChannel("preview");
        expect(on.channel).toBe("preview");
        expect(on.selectedVersion).toBe("1.26.70.20");
    });

    it("shows the versions as loading until they are read", async () => {
        let answer: (views: VersionView[]) => void = () => {};
        const versionsList = vi.fn(() => new Promise<VersionView[]>((resolve) => (answer = resolve)));
        const store = new NewInstanceStore(api({ versionsList }), vi.fn());
        expect(store.versionsLoading).toBe(true);

        const loading = store.load();
        await vi.waitFor(() => expect(versionsList).toHaveBeenCalled());
        expect(store.versionsLoading).toBe(true);

        answer([Samples.version("1.26.60.05", "release")]);
        await loading;
        expect(store.versionsLoading).toBe(false);
        expect(store.selectedVersion).toBe("1.26.60.05");
    });

    it("stops loading when the settings cannot be read", async () => {
        const store = new NewInstanceStore(api({ settingsGet: vi.fn(async () => Promise.reject(new Error("down"))) }), vi.fn());
        await store.load();

        expect(store.versionsLoading).toBe(false);
        expect(store.fault).not.toBeNull();
    });

    it("drops the versions of a channel that come after a newer channel change", async () => {
        const answers: Array<(views: VersionView[]) => void> = [];
        const versionsList = vi.fn(() => new Promise<VersionView[]>((resolve) => answers.push(resolve)));
        const store = new NewInstanceStore(
            api({
                versionsList,
                settingsGet: vi.fn(async () => ({ preview: true, dataDir: "d", logsDir: "l", earlyAmml: false, defaultInstance: null })),
            }),
            vi.fn(),
        );
        const first = store.load();
        await vi.waitFor(() => expect(answers).toHaveLength(1));
        const second = store.setChannel("preview");
        await vi.waitFor(() => expect(answers).toHaveLength(2));

        answers[1]!([Samples.version("1.26.70.20", "preview")]);
        await second;
        answers[0]!([Samples.version("1.26.60.05", "release")]);
        await first;

        expect(store.versions.map((view) => view.version)).toEqual(["1.26.70.20"]);
        expect(store.selectedVersion).toBe("1.26.70.20");
        expect(store.versionsLoading).toBe(false);
    });

    it("picks the first version a build supports and reads the instance names", async () => {
        const store = new NewInstanceStore(api(), vi.fn());
        await store.load();

        expect(store.selectedVersion).toBe("1.26.60.05");
        expect(store.takenNames).toEqual(["taken"]);
        expect(store.summary).toEqual({ ammlVersion: "26.60.1", defaultMods: 4, diskBytes: NewInstanceStore.TYPICAL_BYTES });
    });

    it("create_stays_disabled_while_the_name_has_a_problem", async () => {
        const instanceCreate = vi.fn(async () => 5);
        const navigate = vi.fn();
        const nameProblem = vi.fn(async (name: string) => (name === "taken" ? ("taken" as const) : null));
        const store = new NewInstanceStore(api({ instanceCreate, nameProblem }), navigate);
        await store.load();

        await store.setName("taken");
        expect(store.canCreate).toBe(false);
        expect(store.kitTakenNames).toContain("taken");
        await store.next();
        await store.create();
        expect(instanceCreate).not.toHaveBeenCalled();
        expect(navigate).not.toHaveBeenCalled();

        await store.setName("fresh");
        expect(store.canCreate).toBe(true);
        expect(store.kitTakenNames).toEqual(["taken"]);
    });

    it("tells why a bad name is refused and holds Create back, while empty and taken need no extra line", async () => {
        const problems: Record<string, "bad" | "empty" | "taken"> = { con: "bad", "": "empty", taken: "taken" };
        const nameProblem = vi.fn(async (name: string) => problems[name] ?? null);
        const instanceCreate = vi.fn(async () => 5);
        const store = new NewInstanceStore(api({ nameProblem, instanceCreate }), vi.fn());
        await store.load();

        await store.setName("con");
        expect(store.problemText).toContain("Use another name.");
        expect(store.problemText).toContain("Windows device name such as CON.");
        expect(store.canCreate).toBe(false);
        await store.next();
        await store.create();
        expect(instanceCreate).not.toHaveBeenCalled();

        await store.setName("");
        expect(store.problemText).toBeUndefined();
        expect(store.canCreate).toBe(false);
        await store.setName("taken");
        expect(store.problemText).toBeUndefined();
        expect(store.kitTakenNames).toContain("taken");
        await store.setName("fresh");
        expect(store.problemText).toBeUndefined();
        expect(store.canCreate).toBe(true);
    });

    it("creates the instance and opens the install screen", async () => {
        const instanceCreate = vi.fn(async () => 5);
        const navigate = vi.fn();
        const store = new NewInstanceStore(api({ instanceCreate }), navigate);
        await store.load();
        await store.setName("fresh");

        store.setDataMode("own");
        await store.next();
        await store.create();

        expect(instanceCreate).toHaveBeenCalledWith("fresh", "1.26.60.05", false, true, ["@amml/modmanager", "@a/one"], null);
        expect(navigate).toHaveBeenCalledWith("/instances/install");
    });

    it("keeps the answer of the newest name when an older answer comes late", async () => {
        let release: (value: "bad" | null) => void = () => {};
        const late = new Promise<"bad" | null>((resolve) => (release = resolve));
        const nameProblem = vi.fn().mockReturnValueOnce(late).mockResolvedValueOnce(null);
        const store = new NewInstanceStore(api({ nameProblem }), vi.fn());
        await store.load();

        const first = store.setName("co");
        await store.setName("con-fixed");
        release("bad");
        await first;

        expect(store.problem).toBeNull();
    });

    it("loads the mods of the chosen version on next and ticks all but the blocked ones", async () => {
        const newInstanceMods = vi.fn(api().newInstanceMods);
        const store = new NewInstanceStore(api({ newInstanceMods }), vi.fn());
        await store.load();
        await store.setName("fresh");

        await store.next();

        expect(newInstanceMods).toHaveBeenCalledWith("1.26.60.05");
        expect(store.step).toBe(2);
        expect(store.selected).toEqual(["@amml/modmanager", "@a/one"]);
        expect(store.canCreateMods).toBe(true);
    });

    it("does nothing on next while the name has a problem", async () => {
        const newInstanceMods = vi.fn(api().newInstanceMods);
        const store = new NewInstanceStore(api({ newInstanceMods, nameProblem: vi.fn(async () => "bad" as const) }), vi.fn());
        await store.load();
        await store.setName("con");

        await store.next();

        expect(store.step).toBe(1);
        expect(newInstanceMods).not.toHaveBeenCalled();
    });

    it("reloads the list and resets the ticks after back and another version", async () => {
        const newInstanceMods = vi.fn(api().newInstanceMods);
        const versionsList = vi.fn(async () => [Samples.version("1.26.60.05", "release"), Samples.version("1.26.61.01", "release")]);
        const store = new NewInstanceStore(api({ newInstanceMods, versionsList }), vi.fn());
        await store.load();
        await store.setName("fresh");
        await store.next();
        store.toggle("@a/one", false);
        expect(store.selected).toEqual(["@amml/modmanager"]);

        store.back();
        store.setVersion("1.26.61.01");
        await store.next();

        expect(store.step).toBe(2);
        expect(newInstanceMods).toHaveBeenLastCalledWith("1.26.61.01");
        expect(store.selected).toEqual(["@amml/modmanager", "@a/one"]);
    });

    it("drops a mod list that comes after back", async () => {
        type Mods = ReturnType<typeof Samples.newInstanceMod>[];
        let release: (value: Mods) => void = () => {};
        const late = new Promise<Mods>((resolve) => (release = resolve));
        const store = new NewInstanceStore(api({ newInstanceMods: vi.fn(() => late) }), vi.fn());
        await store.load();
        await store.setName("fresh");

        const pending = store.next();
        store.back();
        release([Samples.newInstanceMod("@amml/modmanager", true)]);
        await pending;

        expect(store.step).toBe(1);
        expect(store.mods).toEqual([]);
        expect(store.selected).toEqual([]);
    });

    it("refuses to untick the core mod", async () => {
        const store = new NewInstanceStore(api(), vi.fn());
        await store.load();
        await store.setName("fresh");
        await store.next();

        store.toggle("@amml/modmanager", false);

        expect(store.selected).toContain("@amml/modmanager");
    });

    it("ticks an optional mod on and off", async () => {
        const store = new NewInstanceStore(api(), vi.fn());
        await store.load();
        await store.setName("fresh");
        await store.next();

        expect(store.mods.map((mod) => mod.id)).toContain("@a/extra");
        expect(store.selected).not.toContain("@a/extra");
        store.toggle("@a/extra", true);
        expect(store.selected).toEqual(["@amml/modmanager", "@a/one", "@a/extra"]);
        store.toggle("@a/extra", false);
        expect(store.selected).toEqual(["@amml/modmanager", "@a/one"]);
    });

    it("sends the ticked ids once when create is called twice", async () => {
        const instanceCreate = vi.fn(async () => 5);
        const navigate = vi.fn();
        const store = new NewInstanceStore(api({ instanceCreate }), navigate);
        await store.load();
        await store.setName("fresh");
        await store.next();
        store.toggle("@a/one", false);

        const first = store.create();
        const second = store.create();
        await Promise.all([first, second]);

        expect(instanceCreate).toHaveBeenCalledTimes(1);
        expect(instanceCreate).toHaveBeenCalledWith("fresh", "1.26.60.05", false, false, ["@amml/modmanager"], null);
        expect(navigate).toHaveBeenCalledWith("/instances/install");
    });

    it("holds create back when the mod list fails", async () => {
        const store = new NewInstanceStore(api({ newInstanceMods: vi.fn(async () => Promise.reject(new Error("offline"))) }), vi.fn());
        await store.load();
        await store.setName("fresh");

        await store.next();

        expect(store.fault).not.toBeNull();
        expect(store.canCreateMods).toBe(false);
    });

    it("clears an old fault of the first step when next moves to the mod step", async () => {
        const store = new NewInstanceStore(api({ nameProblem: vi.fn(async () => Promise.reject(new Error("offline"))) }), vi.fn());
        await store.load();
        await store.setName("fresh");
        expect(store.fault).not.toBeNull();

        await store.next();

        expect(store.step).toBe(2);
        expect(store.fault).toBeNull();
    });

    it("clears the fault and loads the mod list again on retry after a failed list", async () => {
        const newInstanceMods = vi
            .fn(api().newInstanceMods)
            .mockRejectedValueOnce(new Error("offline"))
            .mockImplementation(api().newInstanceMods);
        const store = new NewInstanceStore(api({ newInstanceMods }), vi.fn());
        await store.load();
        await store.setName("fresh");
        await store.next();
        expect(store.canCreateMods).toBe(false);

        await store.retry();

        expect(store.fault).toBeNull();
        expect(newInstanceMods).toHaveBeenCalledTimes(2);
        expect(newInstanceMods).toHaveBeenLastCalledWith("1.26.60.05");
        expect(store.canCreateMods).toBe(true);
    });

    it("keeps the ticks when retry follows a failed create", async () => {
        const newInstanceMods = vi.fn(api().newInstanceMods);
        const instanceCreate = vi.fn(async () => Promise.reject(new Error("busy")));
        const store = new NewInstanceStore(api({ newInstanceMods, instanceCreate }), vi.fn());
        await store.load();
        await store.setName("fresh");
        await store.next();
        store.toggle("@a/one", false);
        await store.create();
        expect(store.fault).not.toBeNull();

        await store.retry();

        expect(store.fault).toBeNull();
        expect(store.selected).toEqual(["@amml/modmanager"]);
        expect(newInstanceMods).toHaveBeenCalledTimes(1);
        expect(store.canCreateMods).toBe(true);
    });

    it("ignores a mod list failure that comes after back", async () => {
        let fail: (reason: Error) => void = () => {};
        const late = new Promise<never>((_, reject) => (fail = reject));
        const store = new NewInstanceStore(api({ newInstanceMods: vi.fn(() => late) }), vi.fn());
        await store.load();
        await store.setName("fresh");

        const pending = store.next();
        store.back();
        fail(new Error("offline"));
        await pending;

        expect(store.fault).toBeNull();
        expect(store.step).toBe(1);
    });
});

describe("NewInstanceStore copy of mod settings", () => {
    const modView = (id: string): ModView => ({
        id,
        title: null,
        origin: "registry",
        registryBase: null,
        enabled: true,
        installedVersion: "1.0.0",
        availableVersion: null,
        api: 2,
        update: "upToDate",
        needsAmml: null,
    }) as ModView;

    function copyApi(overrides: Partial<NewInstanceApi> = {}): NewInstanceApi {
        return api({
            instancesList: vi.fn(async () => [
                Samples.instance("old"),
                Samples.instance("busy", { runningSince: 1 }),
            ]),
            modsList: vi.fn(async () => [modView("@a/extra"), modView("@a/new")]),
            ...overrides,
        });
    }

    it("lists every instance as a source and a running one as not pickable", async () => {
        const store = new NewInstanceStore(copyApi(), vi.fn());
        await store.load();

        expect(store.copyFrom).toBeNull();
        expect(store.copySources.map((source) => [source.id, source.disabled === true])).toEqual([
            ["old", false],
            ["busy", true],
        ]);
        store.setCopyFrom("busy");
        expect(store.copyFrom).toBeNull();
    });

    it("ticks the source's listed mods, keeps the core mod, and never a mod that needs a newer AMML", async () => {
        const store = new NewInstanceStore(copyApi(), vi.fn());
        await store.load();
        await store.setName("fresh");
        store.setCopyFrom("old");

        await store.next();

        expect(store.selected).toEqual(["@amml/modmanager", "@a/extra"]);
    });

    it("names the source mods a copy leaves out, and follows the ticks", async () => {
        const modsList = vi.fn(async () => [modView("@a/one"), { ...modView("@x/unlisted"), title: "Unlisted" }]);
        const store = new NewInstanceStore(copyApi({ modsList }), vi.fn());
        await store.load();
        await store.setName("fresh");
        store.setCopyFrom("old");

        await store.next();
        expect(store.notCopied).toEqual(["Unlisted"]);
        store.toggle("@a/one", false);

        expect(store.notCopied).toEqual(["@a/one", "Unlisted"]);
        store.back();
        expect(store.notCopied).toEqual([]);
    });

    it("sends the source with the create", async () => {
        const instanceCreate = vi.fn(async () => 5);
        const store = new NewInstanceStore(copyApi({ instanceCreate }), vi.fn());
        await store.load();
        await store.setName("fresh");
        store.setCopyFrom("old");
        await store.next();

        await store.create();

        expect(instanceCreate).toHaveBeenCalledWith("fresh", "1.26.60.05", false, false, ["@amml/modmanager", "@a/extra"], "old");
    });
});
