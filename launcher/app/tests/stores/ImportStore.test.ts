import { describe, expect, it, vi } from "vitest";
import type { DataTargetView } from "#lib/bindings/DataTargetView.ts";
import type { ImportReviewView } from "#lib/bindings/ImportReviewView.ts";
import type { JobSnapshot } from "#lib/bindings/JobSnapshot.ts";
import type { ReviewItemView } from "#lib/bindings/ReviewItemView.ts";
import { ImportStore, type ImportApi } from "#lib/stores/ImportStore.svelte.ts";

const shared: DataTargetView = {
    id: "shared",
    folder: "C:\\amml\\data",
    shared: true,
    instances: ["play", "scenes"],
    running: [],
};

function item(world: boolean, overrides: Partial<ReviewItemView> = {}): ReviewItemView {
    return {
        world,
        name: world ? "Skyblock" : "Tools",
        version: world ? null : "1.0.0",
        packKind: world ? null : "resource",
        status: world ? "newWorld" : "new",
        oldVersion: null,
        worlds: [],
        bytes: 1000,
        mode: null,
        nameTaken: false,
        ...overrides,
    };
}

function review(items: ReviewItemView[], bytes = 2000): ImportReviewView {
    const worlds = items.filter((entry) => entry.world).length;
    return {
        target: shared,
        files: [{ file: "C:\\in\\a.mcaddon", name: "a.mcaddon", items, refused: null }],
        packs: items.length - worlds,
        worlds,
        bytes,
        running: null,
    };
}

function api(answer: ImportReviewView, overrides: Partial<ImportApi> = {}): ImportApi {
    return {
        dataTargets: vi.fn(async () => [shared]),
        importReview: vi.fn(async () => answer),
        importStart: vi.fn(async () => 9),
        ...overrides,
    };
}

function done(): JobSnapshot {
    return { id: 9, state: "done" } as unknown as JobSnapshot;
}

describe("ImportStore", () => {
    it("detail import opens review on page target", async () => {
        const calls = api(review([item(false)]));
        const store = new ImportStore(calls, vi.fn(), vi.fn(async () => done()));

        await store.open(["C:\\in\\a.MCADDON"], "shared");

        expect(calls.importReview).toHaveBeenCalledExactlyOnceWith(["C:\\in\\a.MCADDON"], "shared");
        expect(calls.dataTargets).not.toHaveBeenCalled();
        expect(store.step).toBe("review");
        expect(store.fromChoose).toBe(false);
    });

    it("drop of other file types does nothing", async () => {
        const calls = api(review([item(false)]));
        const store = new ImportStore(calls, vi.fn(), vi.fn(async () => done()));

        await store.open(["C:\\in\\notes.txt", "C:\\in\\mod.zip"], "shared");

        expect(calls.importReview).not.toHaveBeenCalled();
        expect(store.step).toBeNull();
    });

    it("import over 200 MiB goes to the progress page", async () => {
        const navigate = vi.fn();
        const watch = vi.fn(async () => done());
        const store = new ImportStore(api(review([item(true)], 300 * 1024 * 1024)), navigate, watch);
        await store.open(["C:\\in\\big.mcworld"], "shared");

        await store.confirm();

        expect(navigate).toHaveBeenCalledWith("/instances/install");
        expect(watch).not.toHaveBeenCalled();
        expect(store.step).toBeNull();
    });

    it("a failed import goes to the progress page with the return path", async () => {
        const navigate = vi.fn();
        const failed = { id: 9, state: "failed" } as unknown as JobSnapshot;
        const store = new ImportStore(
            api(review([item(false)])),
            navigate,
            vi.fn(async () => failed),
            vi.fn(),
            () => "/instances/play",
            () => 42,
        );
        await store.open(["C:\\in\\a.mcpack"], "shared");

        await store.confirm();

        expect(navigate).toHaveBeenCalledExactlyOnceWith(
            `/instances/install?return=${encodeURIComponent("/instances/play?at=42&tab=packs")}`,
        );
    });

    it("after import the tab of the last item opens", async () => {
        const onimported = vi.fn();
        const navigate = vi.fn();
        const store = new ImportStore(api(review([item(false), item(true)])), navigate, vi.fn(async () => done()), onimported);
        await store.open(["C:\\in\\a.mcaddon"], "shared");

        await store.confirm();

        expect(navigate).not.toHaveBeenCalled();
        expect(onimported).toHaveBeenCalledExactlyOnceWith("worlds", shared);
    });

    it("explorer files open choose step with nothing selected", async () => {
        const own: DataTargetView = { ...shared, id: "solo", shared: false, instances: ["solo"] };
        const calls = api(review([item(false)]), { dataTargets: vi.fn(async () => [shared, own]) });
        const store = new ImportStore(calls, vi.fn(), vi.fn(async () => done()));

        await store.open(["C:\\in\\a.mcpack"], null);

        expect(store.step).toBe("choose");
        expect(store.target).toBeNull();
        expect(calls.importReview).not.toHaveBeenCalled();

        store.choose("solo");
        await store.next();

        expect(calls.importReview).toHaveBeenCalledWith(["C:\\in\\a.mcpack"], "solo");
        expect(store.fromChoose).toBe(true);
        store.back();
        expect(store.step).toBe("choose");
    });

    it("single target is selected", async () => {
        const store = new ImportStore(api(review([item(false)])), vi.fn(), vi.fn(async () => done()));

        await store.open(["C:\\in\\a.mcpack"], null);

        expect(store.target).toBe("shared");
    });

    it("files that arrive while the step is open join the list", async () => {
        const store = new ImportStore(api(review([item(false)])), vi.fn(), vi.fn(async () => done()));
        await store.open(["C:\\in\\a.mcpack"], null);

        await store.open(["C:\\in\\b.mcworld", "C:\\in\\a.mcpack"], null);

        expect(store.files).toEqual(["C:\\in\\a.mcpack", "C:\\in\\b.mcworld"]);
    });
});

describe("ImportStore while a game runs", () => {
    it("checks again until the game on the target has closed", async () => {
        vi.useFakeTimers();
        try {
            const running = { ...review([item(false)]), running: "scenes" };
            const free = review([item(false)]);
            const importReview = vi.fn().mockResolvedValueOnce(running).mockResolvedValue(free);
            let scenesRunning = true;
            const dataTargets = vi.fn(async () => [{ ...shared, running: scenesRunning ? ["scenes"] : [] }]);
            const store = new ImportStore(api(free, { importReview, dataTargets }), vi.fn(), vi.fn(async () => done()));

            await store.open(["C:\\in\\a.mcpack"], "shared");
            expect(store.review?.running).toBe("scenes");

            // while the game runs only the cheap target list is read, never the whole review
            await vi.advanceTimersByTimeAsync(ImportStore.RECHECK_MILLIS * 3);
            expect(importReview).toHaveBeenCalledTimes(1);
            expect(dataTargets).toHaveBeenCalledTimes(3);

            scenesRunning = false;
            await vi.advanceTimersByTimeAsync(ImportStore.RECHECK_MILLIS);

            expect(importReview).toHaveBeenCalledTimes(2);
            expect(store.review?.running).toBeNull();
            await vi.advanceTimersByTimeAsync(ImportStore.RECHECK_MILLIS * 3);
            expect(importReview).toHaveBeenCalledTimes(2);
        } finally {
            vi.useRealTimers();
        }
    });

    it("a small import ends with a short confirmation", async () => {
        const store = new ImportStore(api(review([item(false), item(true)])), vi.fn(), vi.fn(async () => done()));
        await store.open(["C:\\in\\a.mcaddon"], "shared");

        await store.confirm();

        expect(store.notice).toBe("Imported 1 pack and 1 world");
    });

    it("cancel clears a fault", async () => {
        const store = new ImportStore(
            api(review([item(false)]), { importReview: vi.fn(async () => Promise.reject(new Error("x"))) }),
            vi.fn(),
            vi.fn(async () => done()),
        );
        await store.open(["C:\\in\\a.mcpack"], "shared");
        expect(store.fault).not.toBeNull();

        store.cancel();

        expect(store.fault).toBeNull();
    });
});

describe("ImportStore cancel during a read", () => {
    it("a review read that ends after cancel does not reopen the dialog", async () => {
        let answer: (view: ImportReviewView) => void = () => {};
        const importReview = vi.fn(() => new Promise<ImportReviewView>((resolve) => (answer = resolve)));
        const store = new ImportStore(api(review([item(false)]), { importReview }), vi.fn(), vi.fn(async () => done()));

        const opening = store.open(["C:\\in\\a.mcpack"], "shared");
        store.cancel();
        answer(review([item(false)]));
        await opening;

        expect(store.step).toBeNull();
        expect(store.review).toBeNull();
    });
});
