import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import InstanceHeader from "../../../src/components/instances/InstanceHeader.svelte";
import InstanceList from "../../../src/components/instances/InstanceList.svelte";
import { InstanceFixtures } from "../../../src/fixtures/instances";
import { instanceHeaderEn, instanceMenuEn, instanceRowEn } from "../../../src/text/en/instances";

const [first, , third] = InstanceFixtures.instances;

function list(defaultId: string | null) {
    const onmenu = vi.fn();
    const instances = InstanceFixtures.instances.map((instance) => ({ ...instance, isDefault: instance.id === defaultId }));
    render(InstanceList, { instances, text: instanceRowEn, menuItems: instanceMenuEn, label: "Instances", onmenu });
    const rows = screen.getAllByRole("listitem");
    const row = (id: string) => rows.find((item) => item.getAttribute("data-instance") === id)!;
    return { onmenu, row };
}

const launch = (row: HTMLElement) => within(row).getByRole("button", { name: "Launch" });

describe("the default instance in the list", () => {
    it("shows the tag and the filled Launch button on its row", () => {
        const { row } = list(third!.id);

        expect(within(row(third!.id)).getByText("Default")).toBeInTheDocument();
        expect(within(row(first!.id)).queryByText("Default")).toBeNull();
        expect(launch(row(third!.id))).toHaveClass("amml-btn--launch");
        expect(launch(row(first!.id))).not.toHaveClass("amml-btn--launch");
    });

    it("keeps the filled Launch button on the first row without a default", () => {
        const { row } = list(null);

        expect(screen.queryByText("Default")).toBeNull();
        expect(launch(row(first!.id))).toHaveClass("amml-btn--launch");
    });

    it("offers Set as default on other rows and Clear default on its own", async () => {
        const { onmenu, row } = list(third!.id);

        await fireEvent.click(within(row(first!.id)).getByRole("button", { name: "More actions" }));
        expect(screen.queryByRole("menuitem", { name: "Clear default" })).toBeNull();
        await fireEvent.click(screen.getByRole("menuitem", { name: "Set as default" }));
        expect(onmenu).toHaveBeenLastCalledWith(first!.id, "set-default");

        await fireEvent.click(within(row(third!.id)).getByRole("button", { name: "More actions" }));
        expect(screen.queryByRole("menuitem", { name: "Set as default" })).toBeNull();
        await fireEvent.click(screen.getByRole("menuitem", { name: "Clear default" }));
        expect(onmenu).toHaveBeenLastCalledWith(third!.id, "clear-default");
    });
});

describe("the default instance on its own page", () => {
    const menuItems = instanceMenuEn.filter((item) => item.id.endsWith("-default"));

    it("shows the tag and the menu item that fits", async () => {
        const onmenu = vi.fn();
        render(InstanceHeader, { instance: { ...first!, isDefault: true }, text: instanceHeaderEn, menuItems, onmenu });

        expect(screen.getByText("Default")).toBeInTheDocument();
        await fireEvent.click(screen.getByRole("button", { name: "More actions" }));
        expect(screen.getAllByRole("menuitem").map((item) => item.textContent?.trim())).toEqual(["Clear default"]);
        await fireEvent.click(screen.getByRole("menuitem", { name: "Clear default" }));
        expect(onmenu).toHaveBeenCalledExactlyOnceWith(first!.id, "clear-default");
    });

    it("shows no tag for another instance", () => {
        render(InstanceHeader, { instance: first!, text: instanceHeaderEn, menuItems });

        expect(screen.queryByText("Default")).toBeNull();
    });
});
