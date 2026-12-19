import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import CopySettingsWizard from "../../src/screens/CopySettingsWizard.svelte";
import { CopySettingsWizardRules } from "../../src/screens/CopySettingsWizard";
import SharedDataSettingsScreen from "../../src/screens/SharedDataSettingsScreen.svelte";
import { SettingsFixtures } from "../../src/fixtures/settings";
import { sharedDataSettingsEn } from "../../src/text/en/sharedDataSettings";

const text = sharedDataSettingsEn.copyWizard;
const base = {
    open: true,
    instances: SettingsFixtures.copyInstances,
    from: "1.26.70.03",
    to: null,
    text,
};

describe("CopySettingsWizard", () => {
    it("leaves the source out of the target list", () => {
        render(CopySettingsWizard, { ...base, step: 2 as const });

        expect(screen.queryByRole("radio", { name: /^1\.26\.70\.03/ })).toBeNull();
        expect(screen.getByRole("radio", { name: /^1\.26\.65\.01/ })).toBeInTheDocument();
        expect(screen.getByText("1.26.70.03 is not listed: it is the source.")).toBeInTheDocument();
        expect(CopySettingsWizardRules.targets(SettingsFixtures.copyInstances, "1.26.70.03").map((o) => o.id)).toEqual([
            "1.26.65.01",
            "26.71-test",
        ]);
    });

    it("cannot pick a running instance", async () => {
        const onfromchange = vi.fn();
        render(CopySettingsWizard, { ...base, from: null, step: 1 as const, onfromchange });

        const running = screen.getByRole("radio", { name: /^26\.71-test.*Running/ });
        expect(running).toHaveAttribute("aria-disabled", "true");
        await fireEvent.click(running);
        expect(onfromchange).not.toHaveBeenCalled();
        await fireEvent.click(screen.getByRole("radio", { name: /^1\.26\.65\.01/ }));
        expect(onfromchange).toHaveBeenCalledExactlyOnceWith("1.26.65.01");
        expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
    });

    it("lists the replaced mods and the mods not copied on the review", () => {
        render(CopySettingsWizard, { ...base, to: "1.26.65.01", step: 3 as const, preview: SettingsFixtures.copyPreview });

        expect(screen.getByText("From 1.26.70.03 → To 1.26.65.01")).toBeInTheDocument();
        const replaced = screen.getByRole("list", { name: "These mods' settings in 1.26.65.01 will be replaced:" });
        expect(within(replaced).getByText("Minimap")).toBeInTheDocument();
        expect(within(replaced).getByText("Servers")).toBeInTheDocument();
        const skipped = screen.getByRole("list", { name: "Not copied:" });
        expect(within(skipped).getByText("Stratum")).toBeInTheDocument();
        expect(within(skipped).getByText("Not installed in 1.26.65.01. Install it, then copy again.")).toBeInTheDocument();
    });

    it("offers Copy settings only on the review step, once the review has a mod to copy", async () => {
        const oncopy = vi.fn();
        const { unmount } = render(CopySettingsWizard, { ...base, step: 1 as const, oncopy });
        expect(screen.queryByRole("button", { name: "Copy settings" })).toBeNull();
        unmount();

        const loading = render(CopySettingsWizard, { ...base, to: "1.26.65.01", step: 3 as const, oncopy });
        expect(screen.getByRole("button", { name: "Copy settings" })).toBeDisabled();
        loading.unmount();

        render(CopySettingsWizard, { ...base, to: "1.26.65.01", step: 3 as const, preview: SettingsFixtures.copyPreview, oncopy });
        await fireEvent.click(screen.getByRole("button", { name: "Copy settings" }));
        expect(oncopy).toHaveBeenCalledOnce();
    });
});

describe("CopySettingsWizard keys", () => {
    it("passes over a running instance with the arrow keys", async () => {
        const ontochange = vi.fn();
        render(CopySettingsWizard, { ...base, step: 2 as const, to: "1.26.65.01", from: "1.26.70.03", instances: [
            ...SettingsFixtures.copyInstances,
            { id: "last", title: "last", detail: "1.26.60.05 · 3 mods" },
        ], ontochange });

        await fireEvent.keyDown(screen.getByRole("radio", { name: /^1\.26\.65\.01/ }), { key: "ArrowDown" });

        expect(ontochange).toHaveBeenCalledExactlyOnceWith("last");
    });
});

describe("ChoiceList with disabled rows", () => {
    const cards = [
        { id: "a", title: "a" },
        { id: "b", title: "b" },
        { id: "c", title: "c", disabled: true },
    ];

    it("wraps up from the first row to the last row that can be chosen", async () => {
        const onfromchange = vi.fn();
        render(CopySettingsWizard, { ...base, from: "a", step: 1 as const, instances: cards, onfromchange });

        await fireEvent.keyDown(screen.getByRole("radio", { name: /^a/ }), { key: "ArrowUp" });

        expect(onfromchange).toHaveBeenCalledExactlyOnceWith("b");
    });

    it("goes to the last row that can be chosen on End", async () => {
        const onfromchange = vi.fn();
        render(CopySettingsWizard, { ...base, from: "a", step: 1 as const, instances: cards, onfromchange });

        await fireEvent.keyDown(screen.getByRole("radio", { name: /^a/ }), { key: "End" });

        expect(onfromchange).toHaveBeenCalledExactlyOnceWith("b");
    });
});

describe("SharedDataSettingsScreen copy panel", () => {
    it("sits after the worlds panel", () => {
        const { container } = render(SharedDataSettingsScreen, {
            stats: SettingsFixtures.sharedStats,
            locations: SettingsFixtures.worldLocations,
            sources: SettingsFixtures.worldSources,
            text: sharedDataSettingsEn,
        });

        const text = container.textContent ?? "";
        expect(text.indexOf("Copy worlds into the shared folder")).toBeGreaterThan(-1);
        expect(text.indexOf("Copy mod settings…")).toBeGreaterThan(text.indexOf("Copy worlds into the shared folder"));
    });

    it("opens the wizard from the panel under the worlds panel", async () => {
        const oncopysettings = vi.fn();
        render(SharedDataSettingsScreen, {
            stats: SettingsFixtures.sharedStats,
            locations: SettingsFixtures.worldLocations,
            sources: SettingsFixtures.worldSources,
            text: sharedDataSettingsEn,
            oncopysettings,
        });

        expect(screen.getByText("Copy each mod's settings and server maps from one instance to another.")).toBeInTheDocument();
        await fireEvent.click(screen.getByRole("button", { name: "Copy mod settings…" }));
        expect(oncopysettings).toHaveBeenCalledOnce();
    });
});
