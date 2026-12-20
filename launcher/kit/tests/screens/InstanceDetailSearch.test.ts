import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it, vi } from "vitest";
import InstanceDetailScreen from "../../src/screens/InstanceDetailScreen.svelte";
import InstancesScreen from "../../src/screens/InstancesScreen.svelte";
import { DataFixtures } from "../../src/fixtures/data";
import { instanceDetailEn } from "../../src/text/en/instanceDetail";
import { instanceMenuEn, instancesEn } from "../../src/text/en/instances";

const header = createRawSnippet(() => ({ render: () => "<div></div>" }));

function show(tab: "worlds" | "packs", query: string, onsearch = vi.fn()) {
    render(InstanceDetailScreen, {
        props: {
            mods: [],
            text: instanceDetailEn,
            header,
            tab,
            worlds: DataFixtures.worlds,
            packs: DataFixtures.packs,
            query,
            onsearch,
        },
    });
    return onsearch;
}

describe("InstanceDetailScreen search", () => {
    it("shows only the worlds whose name holds the query, case ignored", () => {
        show("worlds", "  sky ");

        expect(screen.getByText("Skyblock Classic")).toBeInTheDocument();
        expect(screen.queryByText("Trident Killer")).toBeNull();
        expect(screen.getByRole("tab", { name: /Worlds/ })).toHaveTextContent(String(DataFixtures.worlds.length));
    });

    it("shows only the packs whose name holds the query", () => {
        show("packs", "TOOLS");

        expect(screen.getAllByText("Better Tools")).toHaveLength(2);
        expect(screen.queryByText("Faithful 32x")).toBeNull();
    });

    it("says nothing matched", () => {
        show("packs", "zzz");

        expect(screen.getByText("No packs match “zzz”.")).toBeInTheDocument();
    });

    it("typing in the field sends the text", async () => {
        const onsearch = show("worlds", "");

        await fireEvent.input(screen.getByRole("searchbox", { name: "Search worlds" }), { target: { value: "red" } });

        expect(onsearch).toHaveBeenCalledWith("red");
    });
});

describe("InstancesScreen before the first read", () => {
    it("shows no empty state while the list is not read yet", () => {
        render(InstancesScreen, { props: { instances: [], loaded: false, text: instancesEn, menuItems: instanceMenuEn } });

        expect(screen.queryByText(instancesEn.empty.title)).toBeNull();
    });

    it("shows the empty state once the read ends with no instance", () => {
        render(InstancesScreen, { props: { instances: [], loaded: true, text: instancesEn, menuItems: instanceMenuEn } });

        expect(screen.getByText(instancesEn.empty.title)).toBeInTheDocument();
    });
});
