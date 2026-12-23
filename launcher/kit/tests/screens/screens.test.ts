import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it, vi } from "vitest";
import FirstRunAdoptScreen from "../../src/screens/FirstRunAdoptScreen.svelte";
import InstallProgressScreen from "../../src/screens/InstallProgressScreen.svelte";
import InstancesScreen from "../../src/screens/InstancesScreen.svelte";
import InstanceDetailScreen from "../../src/screens/InstanceDetailScreen.svelte";
import { ModFixtures } from "../../src/fixtures/mods";
import { instanceDetailEn } from "../../src/text/en/instanceDetail";
import { InstancesScreenRules } from "../../src/screens/InstancesScreen";
import FirstRunChecksScreen from "../../src/screens/FirstRunChecksScreen.svelte";
import NewInstanceScreen from "../../src/screens/NewInstanceScreen.svelte";
import { NewInstanceScreenRules } from "../../src/screens/NewInstanceScreen";
import NewInstanceModsScreen from "../../src/screens/NewInstanceModsScreen.svelte";
import { NewInstanceModsScreenRules } from "../../src/screens/NewInstanceModsScreen";
import { InstallFixtures } from "../../src/fixtures/install";
import { InstanceFixtures } from "../../src/fixtures/instances";
import { SetupFixtures } from "../../src/fixtures/setup";
import { firstRunChecksEn } from "../../src/text/en/firstRunChecks";
import { faultsEn } from "../../src/text/en/faults";
import { firstRunAdoptEn } from "../../src/text/en/firstRunAdopt";
import { installProgressEn } from "../../src/text/en/installProgress";
import { instanceMenuEn, instancesEn } from "../../src/text/en/instances";
import { newInstanceEn } from "../../src/text/en/newInstance";
import { newInstanceModsEn } from "../../src/text/en/newInstanceMods";

describe("InstancesScreen", () => {
    it("totals the updates and the instances that have them", () => {
        expect(InstancesScreenRules.updateTotals(InstanceFixtures.instances)).toEqual({ updates: 3, instances: 2 });
    });

    it("shows the banner with the totals and hides it when nothing has an update", () => {
        const { unmount } = render(InstancesScreen, {
            instances: InstanceFixtures.instances,
            text: instancesEn,
            menuItems: instanceMenuEn,
        });
        expect(screen.getByText("3 updates available")).toBeInTheDocument();
        expect(screen.getByText(/in 2 instances\./)).toBeInTheDocument();
        unmount();

        render(InstancesScreen, {
            instances: InstanceFixtures.instances.map((instance) => ({ ...instance, updateCount: 0 })),
            text: instancesEn,
            menuItems: instanceMenuEn,
        });
        expect(screen.queryByText(/updates? available/)).toBeNull();
    });

    it("shows the empty state with no instance, and its New instance button calls onnew", async () => {
        const onnew = vi.fn();
        render(InstancesScreen, { instances: [], text: instancesEn, menuItems: instanceMenuEn, onnew });
        expect(screen.getByRole("heading", { name: "No instances yet." })).toBeInTheDocument();
        expect(screen.getByText("Instances · 0")).toBeInTheDocument();
        expect(screen.queryByRole("list", { name: "Instances" })).toBeNull();
        expect(screen.queryByText(/updates? available/)).toBeNull();

        await fireEvent.click(screen.getByRole("button", { name: "New instance" }));

        expect(onnew).toHaveBeenCalledOnce();
    });

    it("lists the instances and no empty state when there are some", () => {
        render(InstancesScreen, { instances: InstanceFixtures.instances, text: instancesEn, menuItems: instanceMenuEn });
        expect(screen.getByRole("list", { name: "Instances" })).toBeInTheDocument();
        expect(screen.queryByText("No instances yet.")).toBeNull();
    });
});

describe("NewInstanceScreenRules", () => {
    const versions = InstanceFixtures.versions;

    it("lists only the versions of the channel", () => {
        expect(NewInstanceScreenRules.visible(versions, "preview").map((version) => version.version)).toEqual([
            "1.26.70.20",
            "1.26.70.10",
        ]);
    });

    it("allows only a listed, supported version of the channel", () => {
        expect(NewInstanceScreenRules.selectable(versions, "release", "1.26.60.5")).toBe(true);
        expect(NewInstanceScreenRules.selectable(versions, "release", "1.26.50.2")).toBe(false);
        expect(NewInstanceScreenRules.selectable(versions, "release", "1.26.70.20")).toBe(false);
        expect(NewInstanceScreenRules.selectable(versions, "release", undefined)).toBe(false);
    });
});

describe("NewInstanceScreen", () => {
    const base = {
        versions: InstanceFixtures.versions,
        takenNames: [],
        summary: InstanceFixtures.summary,
        text: newInstanceEn,
        channel: "release" as const,
        selectedVersion: "1.26.60.5",
        name: " players ",
        dataMode: "shared" as const,
    };

    it("draws the summary and sends the chosen version with the trimmed name", async () => {
        const oncreate = vi.fn();
        render(NewInstanceScreen, { ...base, oncreate });
        expect(screen.getByText("AMML 26.60.5")).toBeInTheDocument();
        expect(screen.getByText("6 default mods")).toBeInTheDocument();
        expect(screen.getByText("About 1.9 GB on disk.")).toBeInTheDocument();

        await fireEvent.click(screen.getByRole("button", { name: "Next" }));

        expect(oncreate).toHaveBeenCalledExactlyOnceWith({ name: "players", dataMode: "shared", version: "1.26.60.5" });
    });

    it("asks for a channel change and keeps the channel it was given", async () => {
        const onchannelchange = vi.fn();
        render(NewInstanceScreen, { ...base, onchannelchange });
        await fireEvent.click(screen.getByRole("radio", { name: "Preview" }));
        expect(onchannelchange).toHaveBeenCalledExactlyOnceWith("preview");
        expect(screen.getByRole("radio", { name: "Release" })).toHaveAttribute("aria-checked", "true");
    });

    it("shows the problem and keeps Create off", () => {
        render(NewInstanceScreen, { ...base, problem: "Use another name." });
        expect(screen.getByRole("alert")).toHaveTextContent("Use another name.");
        expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
    });

    it("hides the release and preview switch when preview builds are off", () => {
        render(NewInstanceScreen, { ...base, showPreview: false });
        expect(screen.queryByRole("radio", { name: "Preview" })).toBeNull();
        expect(screen.queryByRole("radio", { name: "Release" })).toBeNull();
    });

    it("asks for a version change when the list is moved with the arrow keys", async () => {
        const onversionchange = vi.fn();
        render(NewInstanceScreen, { ...base, selectedVersion: "1.26.52.3", onversionchange });
        await fireEvent.keyDown(screen.getByRole("radio", { name: /1\.26\.52\.3/ }), { key: "ArrowDown" });
        expect(onversionchange).toHaveBeenCalledExactlyOnceWith("1.26.51.1");
    });

    it("does not create without a chosen version", async () => {
        const oncreate = vi.fn();
        render(NewInstanceScreen, { ...base, selectedVersion: undefined, oncreate });
        expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
    });

    it("shows placeholder rows, no summary and Next off while the versions load", () => {
        const { container } = render(NewInstanceScreen, { ...base, loading: true });

        const list = screen.getByRole("radiogroup", { name: "Loading game versions" });
        expect(list).toHaveAttribute("aria-busy", "true");
        expect(container.querySelectorAll(".amml-version-list__loading").length).toBeGreaterThan(0);
        expect(screen.queryByRole("radio", { name: /1\.26\.60\.5/ })).toBeNull();
        expect(screen.queryByText("AMML 26.60.5")).toBeNull();
        expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
    });
});

describe("NewInstanceModsScreen", () => {
    const mods = InstanceFixtures.newInstanceMods;
    const locked = mods.find((mod) => mod.lockedNote !== undefined)!.id;
    const blocked = mods.find((mod) => mod.state === "needsAmml")!.id;
    const optional = mods.find((mod) => mod.optional === true)!.id;
    const defaults = NewInstanceModsScreenRules.initial(mods);
    const base = { mods, selected: defaults, loading: false, canCreate: true, text: newInstanceModsEn };

    it("ticks every row but the optional and needs-AMML ones", () => {
        expect(defaults).toHaveLength(8);
        expect(defaults).toContain(locked);
        expect(defaults).not.toContain(blocked);
        expect(defaults).not.toContain(optional);
    });

    it("initial leaves optional rows unticked", () => {
        const core = mods[0]!;
        const plain = mods[1]!;
        const rows = [core, plain, { ...plain, id: "@o/pt", optional: true }, { ...plain, id: "@n/a", state: "needsAmml" as const }];
        expect(NewInstanceModsScreenRules.initial(rows)).toEqual([core.id, plain.id]);
        expect(NewInstanceModsScreenRules.toggle(rows, [core.id], "@o/pt", true)).toEqual([core.id, "@o/pt"]);
    });

    it("refuses a locked id and a needs-AMML id, and unticks a default", () => {
        expect(NewInstanceModsScreenRules.toggle(mods, defaults, locked, false)).toEqual(defaults);
        expect(NewInstanceModsScreenRules.toggle(mods, defaults, blocked, true)).toEqual(defaults);
        const other = defaults.find((id) => id !== locked)!;
        expect(NewInstanceModsScreenRules.toggle(mods, defaults, other, false)).toEqual(defaults.filter((id) => id !== other));
    });

    it("says the rows are the default AMML mods and that other mods can be added later", () => {
        render(NewInstanceModsScreen, base);

        expect(screen.getByRole("heading", { name: "Choose the default mods" })).toBeInTheDocument();
        expect(screen.getByText("default AMML mods")).toBeInTheDocument();
        expect(screen.getByText(/add other mods from the catalog after the instance is installed/)).toBeInTheDocument();
    });

    it("shows the count in Create and calls oncreate", async () => {
        const oncreate = vi.fn();
        render(NewInstanceModsScreen, { ...base, oncreate });

        await fireEvent.click(screen.getByRole("button", { name: "Create · 8 mods" }));
        expect(oncreate).toHaveBeenCalledOnce();
    });

    it("toggles a row with the opposite of its checked state when its name is clicked", async () => {
        const ontoggle = vi.fn();
        const mod = mods.find((entry) => entry.id !== locked && entry.state !== "needsAmml")!;
        render(NewInstanceModsScreen, { ...base, ontoggle });

        await fireEvent.click(screen.getByText(mod.title));

        expect(ontoggle).toHaveBeenCalledWith(mod.id, false);
    });

    it("shows Create with no count while the mods load", () => {
        render(NewInstanceModsScreen, { ...base, loading: true });

        expect(screen.getByRole("button", { name: "Create" })).toBeInTheDocument();
    });

    it("holds Create back when canCreate is false", () => {
        render(NewInstanceModsScreen, { ...base, canCreate: false });

        expect(screen.getByRole("button", { name: "Create · 8 mods" })).toBeDisabled();
    });

    it("shows loading rows and no mod rows while loading", () => {
        const { container } = render(NewInstanceModsScreen, { ...base, loading: true });

        expect(container.querySelectorAll(".amml-loading-row").length).toBeGreaterThan(0);
        expect(screen.queryAllByRole("checkbox")).toHaveLength(0);
    });
});

describe("FirstRunAdoptScreen", () => {
    it("asks for another source with the arrow keys and keeps the one it was given", async () => {
        const onselect = vi.fn();
        render(FirstRunAdoptScreen, {
            instances: SetupFixtures.adopted,
            choices: SetupFixtures.choices,
            selected: "instance",
            text: firstRunAdoptEn,
            onselect,
        });
        await fireEvent.keyDown(screen.getByRole("radio", { name: /1\.26\.60\.05 instance/ }), { key: "ArrowDown" });
        expect(onselect).toHaveBeenCalledExactlyOnceWith("store");
        expect(screen.getByRole("radio", { name: /1\.26\.60\.05 instance/ })).toHaveAttribute("aria-checked", "true");
    });

    it("busy disables Next", () => {
        const props = {
            instances: SetupFixtures.adopted,
            choices: SetupFixtures.choices,
            selected: "instance",
            text: firstRunAdoptEn,
        };
        const { unmount } = render(FirstRunAdoptScreen, props);
        expect(screen.getByRole("button", { name: firstRunAdoptEn.next })).toBeEnabled();
        unmount();
        render(FirstRunAdoptScreen, { ...props, busy: true });
        expect(screen.getByRole("button", { name: firstRunAdoptEn.next })).toBeDisabled();
    });
});

describe("InstallProgressScreen", () => {
    const running = {
        name: InstallFixtures.name,
        steps: InstallFixtures.steps,
        progress: InstallFixtures.progress,
        stepNumber: InstallFixtures.stepNumber,
        stepTotal: InstallFixtures.stepTotal,
        text: installProgressEn,
    };

    const failed = {
        ...running,
        steps: InstallFixtures.failedSteps,
        fault: InstallFixtures.fault,
        faultText: faultsEn[InstallFixtures.fault.kind],
        restored: true,
    };

    it("shows the progress and Cancel install while the install runs", async () => {
        const oncancel = vi.fn();
        render(InstallProgressScreen, { ...running, oncancel });
        expect(screen.getByRole("heading", { name: "Creating 1.26.51.1-players" })).toBeInTheDocument();
        expect(screen.getByText("Step 3 of 6")).toBeInTheDocument();
        expect(screen.getByRole("progressbar")).toBeInTheDocument();
        expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();

        await fireEvent.click(screen.getByRole("button", { name: "Cancel install" }));

        expect(oncancel).toHaveBeenCalledOnce();
    });

    it("shows the fault, the restored note and the retry action when it failed", async () => {
        const onretry = vi.fn();
        const onshowlog = vi.fn();
        render(InstallProgressScreen, { ...failed, onretry, onshowlog });
        expect(screen.getByRole("heading", { name: "Could not create 1.26.51.1-players" })).toBeInTheDocument();
        expect(screen.getByText("Stopped at step 3 of 6")).toBeInTheDocument();
        expect(screen.getByText("Download failed on both mirrors.")).toBeInTheDocument();
        expect(screen.getByText("Your Store version was put back.")).toBeInTheDocument();
        expect(screen.queryByRole("progressbar")).toBeNull();
        expect(screen.queryByRole("button", { name: "Cancel install" })).toBeNull();

        await fireEvent.click(screen.getByRole("button", { name: "Try again" }));
        await fireEvent.click(screen.getByRole("button", { name: "Show log" }));

        expect(onretry).toHaveBeenCalledOnce();
        expect(onshowlog).toHaveBeenCalledOnce();
    });

    it("leaves out the restored note unless the app says the Store version is back", () => {
        render(InstallProgressScreen, { ...failed, restored: false });
        expect(screen.queryByText("Your Store version was put back.")).toBeNull();
    });

    it("marks the failed step for assistive technology", () => {
        render(InstallProgressScreen, failed);
        expect(screen.getByText("Failed")).toHaveClass("amml-visually-hidden");
    });

    it("without onback and oncancel shows no back link and no cancel button", () => {
        render(InstallProgressScreen, running);
        expect(screen.queryByText("Instances")).toBeNull();
        expect(screen.queryByRole("button", { name: "Cancel install" })).toBeNull();
        expect(screen.getByRole("button", { name: "Show log" })).toBeInTheDocument();
    });

    it("shows the eyebrow above the title", () => {
        render(InstallProgressScreen, {
            ...running,
            text: { ...installProgressEn, eyebrow: "Setting up shared data" },
        });
        const eyebrow = screen.getByText("Setting up shared data");
        const title = screen.getByRole("heading", { name: "Creating 1.26.51.1-players" });
        expect(eyebrow.compareDocumentPosition(title) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it("failed with other shows Try again, the other action and Show log in that order, and other calls onother", async () => {
        const onother = vi.fn();
        render(InstallProgressScreen, {
            ...failed,
            text: { ...installProgressEn, other: "Choose another source" },
            onretry: vi.fn(),
            onother,
        });
        const names = screen.getAllByRole("button").map((button) => button.textContent?.trim());
        expect(names).toEqual(["Try again", "Choose another source", "Show log"]);

        await fireEvent.click(screen.getByRole("button", { name: "Choose another source" }));

        expect(onother).toHaveBeenCalledOnce();
    });
});

describe("FirstRunChecksScreen", () => {
    it("holds Next back when asked and keeps Skip on", async () => {
        const onnext = vi.fn();
        const onskip = vi.fn();
        render(FirstRunChecksScreen, { checks: SetupFixtures.checks, text: firstRunChecksEn, nextDisabled: true, onnext, onskip });

        const next = screen.getByRole("button", { name: "Next" });
        expect(next).toBeDisabled();
        await fireEvent.click(next);
        await fireEvent.click(screen.getByRole("button", { name: "Skip" }));

        expect(onnext).not.toHaveBeenCalled();
        expect(onskip).toHaveBeenCalledOnce();
    });

    it("lets Next through by default", async () => {
        const onnext = vi.fn();
        render(FirstRunChecksScreen, { checks: SetupFixtures.checks, text: firstRunChecksEn, onnext });

        await fireEvent.click(screen.getByRole("button", { name: "Next" }));

        expect(onnext).toHaveBeenCalledOnce();
    });
});

describe("NewInstanceScreen copy of mod settings", () => {
    const base = {
        versions: InstanceFixtures.versions,
        takenNames: [],
        summary: InstanceFixtures.summary,
        text: newInstanceEn,
        channel: "release" as const,
        selectedVersion: "1.26.60.5",
        name: "players",
        dataMode: "shared" as const,
        copySources: [
            { id: "1.26.70.03", label: "1.26.70.03" },
            { id: "26.71-test", label: "26.71-test · running, close it first", disabled: true },
        ],
    };

    it("defaults to no copy", () => {
        render(NewInstanceScreen, base);

        const select = screen.getByRole("combobox", { name: "Copy mod settings from" });
        expect(select).toHaveValue("");
        expect(within(select).getByRole("option", { name: "Don't copy" })).toBeInTheDocument();
        expect(screen.getByText("Each mod's settings and server maps. Worlds follow the choice above.")).toBeInTheDocument();
    });

    it("cannot pick a running instance and sends a pick as the instance name", async () => {
        const oncopyfromchange = vi.fn();
        render(NewInstanceScreen, { ...base, oncopyfromchange });

        const select = screen.getByRole("combobox", { name: "Copy mod settings from" });
        expect(within(select).getByRole("option", { name: "26.71-test · running, close it first" })).toBeDisabled();
        await fireEvent.change(select, { target: { value: "1.26.70.03" } });
        expect(oncopyfromchange).toHaveBeenCalledExactlyOnceWith("1.26.70.03");
        await fireEvent.change(select, { target: { value: "" } });
        expect(oncopyfromchange).toHaveBeenLastCalledWith(null);
    });

    it("has no copy picker when the app gives no sources", () => {
        render(NewInstanceScreen, { ...base, copySources: undefined });

        expect(screen.queryByRole("combobox", { name: "Copy mod settings from" })).toBeNull();
    });
});

describe("NewInstanceModsScreenRules.fromSource", () => {
    it("ticks the source's mods and every locked row, never a row that needs a newer AMML", () => {
        const mods = InstanceFixtures.newInstanceMods;
        const locked = mods.filter((mod) => mod.lockedNote !== undefined).map((mod) => mod.id);
        const blocked = mods.find((mod) => mod.state === "needsAmml")!.id;
        const plain = mods.find((mod) => mod.lockedNote === undefined && mod.state !== "needsAmml")!.id;

        const ticked = NewInstanceModsScreenRules.fromSource(mods, [plain, blocked, "@x/not-listed"]);

        expect(ticked).toEqual(mods.filter((mod) => locked.includes(mod.id) || mod.id === plain).map((mod) => mod.id));
    });
});

describe("NewInstanceModsScreen not-copied note", () => {
    const mods = InstanceFixtures.newInstanceMods;

    it("lists each source mod that is not ticked, by name", () => {
        const source = [
            { id: mods[0]!.id, name: "First" },
            { id: "@x/unlisted", name: "Unlisted" },
        ];

        expect(NewInstanceModsScreenRules.notCopied(source, [mods[0]!.id])).toEqual(["Unlisted"]);
        expect(NewInstanceModsScreenRules.notCopied(source, [])).toEqual(["First", "Unlisted"]);
    });

    it("shows the note under the list, and none without names", () => {
        const base = { mods, selected: [], loading: false, canCreate: true, text: newInstanceModsEn };
        const { unmount } = render(NewInstanceModsScreen, { ...base, notCopied: ["Stratum", "Peek"] });

        expect(screen.getByRole("status")).toHaveTextContent("Settings not copied for Stratum, Peek");
        unmount();

        render(NewInstanceModsScreen, base);
        expect(screen.queryByRole("status")).toBeNull();
    });
});

describe("InstanceDetailScreen notice", () => {
    const props = {
        mods: ModFixtures.installed,
        text: instanceDetailEn,
        header: createRawSnippet(() => ({ render: () => "<header></header>" })),
        notice: createRawSnippet(() => ({ render: () => "<p>Old manager</p>" })),
    };

    it("draws the notice above the mod table and on no other tab", () => {
        const { unmount } = render(InstanceDetailScreen, props);
        const notice = screen.getByText("Old manager");
        const table = screen.getByRole("table", { name: instanceDetailEn.tableLabel });
        expect(notice.compareDocumentPosition(table) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
        unmount();

        render(InstanceDetailScreen, { ...props, tab: "worlds" });
        expect(screen.queryByText("Old manager")).toBeNull();
    });
});
