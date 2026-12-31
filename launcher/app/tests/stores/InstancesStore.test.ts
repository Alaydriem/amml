import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ApiFault } from "#lib/api/ApiFault.ts";
import { InstancesStore, type InstancesApi } from "#lib/stores/InstancesStore.svelte.ts";
import { Samples } from "../support/Samples.ts";

function api(list: () => ReturnType<InstancesApi["instancesList"]>, overrides: Partial<InstancesApi> = {}): InstancesApi {
    return {
        instancesList: vi.fn(list),
        instanceLaunch: vi.fn(async () => {}),
        instanceDelete: vi.fn(async () => {}),
        openPath: vi.fn(async () => {}),
        dataTargets: vi.fn(async () => []),
        settingsGet: vi.fn(async () => Samples.settings(null)),
        settingsSetDefaultInstance: vi.fn(async () => {}),
        ...overrides,
    };
}

describe("InstancesStore", () => {
    beforeEach(() => vi.useFakeTimers());
    afterEach(() => vi.useRealTimers());

    it("polls only while an instance runs", async () => {
        let running = true;
        const calls = vi.fn();
        const store = new InstancesStore(
            api(async () => {
                calls();
                return [Samples.instance("play", { runningSince: running ? 1 : null })];
            }),
            vi.fn(),
        );

        await store.load();
        expect(calls).toHaveBeenCalledTimes(1);
        await vi.advanceTimersByTimeAsync(InstancesStore.POLL_MILLIS * 3);
        expect(calls).toHaveBeenCalledTimes(4);

        running = false;
        await vi.advanceTimersByTimeAsync(InstancesStore.POLL_MILLIS);
        const stopped = calls.mock.calls.length;
        await vi.advanceTimersByTimeAsync(InstancesStore.POLL_MILLIS * 5);
        expect(calls).toHaveBeenCalledTimes(stopped);
        store.dispose();
    });

    it("reads the list again after a launch from outside the window, until it is disposed", async () => {
        let running = false;
        let launched: () => void = () => {};
        const stop = vi.fn();
        const store = new InstancesStore(
            api(async () => [Samples.instance("play", { runningSince: running ? 1 : null })]),
            vi.fn(),
        );
        await store.watch({
            subscribeLaunched: async (receive) => {
                launched = receive;
                return stop;
            },
        });
        await store.load();

        running = true;
        launched();
        await vi.advanceTimersByTimeAsync(0);

        expect(store.views[0]?.runningSince).toBe(1);
        store.dispose();
        expect(stop).toHaveBeenCalled();
    });

    it("shows the rows before the data folders are read", async () => {
        let release: (value: []) => void = () => {};
        const targets = new Promise<[]>((resolve) => (release = resolve));
        const store = new InstancesStore(
            api(async () => [Samples.instance("play")], { dataTargets: vi.fn(() => targets) }),
            vi.fn(),
        );

        const loading = store.load();
        await vi.advanceTimersByTimeAsync(0);

        expect(store.loaded).toBe(true);
        expect(store.views.map((view) => view.name)).toEqual(["play"]);
        release([]);
        await loading;
    });

    it("does not poll when no instance runs", async () => {
        const calls = vi.fn();
        const store = new InstancesStore(
            api(async () => {
                calls();
                return [Samples.instance("play")];
            }),
            vi.fn(),
        );

        await store.load();
        await vi.advanceTimersByTimeAsync(InstancesStore.POLL_MILLIS * 5);

        expect(calls).toHaveBeenCalledTimes(1);
    });

    it("deletes only after the confirmation, with the name as the confirm text", async () => {
        const instanceDelete = vi.fn(async () => {});
        const store = new InstancesStore(api(async () => [Samples.instance("play")], { instanceDelete }), vi.fn());
        await store.load();

        await store.menuAction("play", "delete");
        expect(store.pendingDelete?.name).toBe("play");
        expect(instanceDelete).not.toHaveBeenCalled();

        store.cancelDelete();
        await store.confirmDelete();
        expect(instanceDelete).not.toHaveBeenCalled();

        await store.menuAction("play", "delete");
        await store.confirmDelete();
        expect(instanceDelete).toHaveBeenCalledExactlyOnceWith("play", "play");
        expect(store.pendingDelete).toBeNull();
    });

    it("opens the folder of an instance and the page of the first instance with updates", async () => {
        const openPath = vi.fn(async () => {});
        const navigate = vi.fn();
        const store = new InstancesStore(
            api(async () => [Samples.instance("one"), Samples.instance("two", { updateCount: 2 })], { openPath }),
            navigate,
        );
        await store.load();

        await store.menuAction("one", "open-folder");
        store.review();
        store.open("a b");
        store.newInstance();

        expect(openPath).toHaveBeenCalledWith("C:\\Users\\me\\AppData\\Local\\amml\\instances\\one");
        expect(navigate.mock.calls.map((call) => call[0])).toEqual(["/instances/two", "/instances/a%20b", "/instances/new"]);
    });

    it("shows the fault of a refused launch and keeps the list", async () => {
        const refused = { kind: "instance-running" as const, code: null, values: { name: "play" }, restored: false };
        const store = new InstancesStore(
            api(async () => [Samples.instance("play")], {
                instanceLaunch: vi.fn(async () => {
                    throw new ApiFault(refused);
                }),
            }),
            vi.fn(),
        );
        await store.load();

        await store.launch("play");

        expect(store.fault?.kind).toBe("instance-running");
        expect(store.views).toHaveLength(1);
    });

    it("words each instance for the kit", async () => {
        const store = new InstancesStore(api(async () => [Samples.instance("play", { ammlVersion: null })]), vi.fn(), () => 0);
        await store.load();

        const [shown] = store.instances();

        expect(shown?.ammlVersion).toBe("unknown version");
        expect(shown?.folder).toBe("%LOCALAPPDATA%\\amml\\instances\\play");
        expect(shown?.activity).toBe("never played");
    });
});

describe("InstancesStore drops", () => {
    it("drop on instances opens choose step with dropped files", async () => {
        const ondrop = vi.fn(async () => {});
        const store = new InstancesStore(api(async () => []), vi.fn(), Date.now, ondrop);

        await store.drop(["C:\\in\\a.mcpack", "C:\\in\\notes.txt", "C:\\in\\b.MCWORLD"]);

        expect(ondrop).toHaveBeenCalledExactlyOnceWith(["C:\\in\\a.mcpack", "C:\\in\\b.MCWORLD"], null);
    });

    it("drop of only other types does nothing", async () => {
        const ondrop = vi.fn(async () => {});
        const store = new InstancesStore(api(async () => []), vi.fn(), Date.now, ondrop);

        await store.drop(["C:\\in\\notes.txt", "C:\\in\\mod.zip"]);

        expect(ondrop).not.toHaveBeenCalled();
    });
});

describe("InstancesStore drop targets", () => {
    const targets = [
        { id: "shared", folder: "C:\\amml\\data", shared: true, instances: ["play", "scenes"], running: [] },
        { id: "own:prores", folder: "C:\\amml\\instances\\prores", shared: false, instances: ["prores"], running: [] },
    ];

    async function loaded(ondrop = vi.fn(async () => {})) {
        const list = async () => [Samples.instance("play"), Samples.instance("scenes"), Samples.instance("prores")];
        const store = new InstancesStore(api(list, { dataTargets: vi.fn(async () => targets) }), vi.fn(), Date.now, ondrop);
        await store.load();
        return store;
    }

    it("over_a_shared_row_targets_every_shared_instance", async () => {
        const store = await loaded();

        store.dropOver("scenes");

        expect(store.dropTarget?.ids).toEqual(["play", "scenes"]);
        expect(store.dropTarget?.title).toBe("Release to import into shared data");
    });

    it("over_an_own_row_targets_that_instance", async () => {
        const store = await loaded();

        store.dropOver("prores");

        expect(store.dropTarget).toEqual({
            ids: ["prores"],
            title: "Release to import here",
            detail: "Own data folder · only this instance",
        });
    });

    it("over_no_row_targets_nothing", async () => {
        const store = await loaded();
        store.dropOver("play");

        store.dropOver(null);

        expect(store.dropTarget).toBeNull();
    });

    it("a_drop_on_a_row_opens_the_review_for_its_target", async () => {
        const ondrop = vi.fn(async () => {});
        const store = await loaded(ondrop);

        await store.drop(["C:\\in\\a.mcpack"], "prores");

        expect(ondrop).toHaveBeenCalledExactlyOnceWith(["C:\\in\\a.mcpack"], "own:prores");
        expect(store.dropTarget).toBeNull();
    });

    it("a_drop_off_the_rows_opens_choose_where", async () => {
        const ondrop = vi.fn(async () => {});
        const store = await loaded(ondrop);

        await store.drop(["C:\\in\\a.mcpack"], null);

        expect(ondrop).toHaveBeenCalledExactlyOnceWith(["C:\\in\\a.mcpack"], null);
    });
});


describe("InstancesStore default instance", () => {
    const list = async () => [Samples.instance("play"), Samples.instance("other")];
    const marked = (store: InstancesStore) => store.instances().filter((instance) => instance.isDefault).map((instance) => instance.id);

    function held(start: string | null) {
        let name = start;
        const set = vi.fn(async (next: string | null) => {
            name = next;
        });
        return { set, overrides: { settingsGet: vi.fn(async () => Samples.settings(name)), settingsSetDefaultInstance: set } };
    }

    it("marks the instance the settings name, and none for a name that no instance has", async () => {
        for (const [name, expected] of [["other", ["other"]], ["gone", []], [null, []]] as const) {
            const store = new InstancesStore(api(list, held(name).overrides), vi.fn());
            await store.load();
            expect(marked(store)).toEqual(expected);
        }
    });

    it("sets and clears the default from the row menu and shows it at once", async () => {
        const { set, overrides } = held(null);
        const store = new InstancesStore(api(list, overrides), vi.fn());
        await store.load();

        await store.menuAction("other", "set-default");
        expect(set).toHaveBeenLastCalledWith("other");
        expect(marked(store)).toEqual(["other"]);

        await store.menuAction("other", "clear-default");
        expect(set).toHaveBeenLastCalledWith(null);
        expect(marked(store)).toEqual([]);
    });

    it("shows the default instance first and keeps the order of the others", async () => {
        const three = async () => ["alpha", "beta", "play"].map((name) => Samples.instance(name, { updateCount: 1 }));
        const names = (store: InstancesStore) => store.instances().map((instance) => instance.id);
        const navigate = vi.fn();
        const store = new InstancesStore(api(three, held("play").overrides), navigate);
        await store.load();
        expect(names(store)).toEqual(["play", "alpha", "beta"]);
        store.review();
        expect(navigate).toHaveBeenLastCalledWith("/instances/play");

        await store.menuAction("beta", "set-default");
        expect(names(store)).toEqual(["beta", "alpha", "play"]);

        await store.menuAction("beta", "clear-default");
        expect(names(store)).toEqual(["alpha", "beta", "play"]);
    });

    it("shows the fault of a save that fails and keeps the old default", async () => {
        const { overrides } = held("play");
        const failure = { kind: "other", message: "no" };
        const store = new InstancesStore(
            api(list, { ...overrides, settingsSetDefaultInstance: vi.fn(async () => Promise.reject(failure)) }),
            vi.fn(),
        );
        await store.load();

        await store.menuAction("other", "set-default");

        expect(store.fault).toEqual(ApiFault.of(failure));
        expect(marked(store)).toEqual(["play"]);
    });
});
