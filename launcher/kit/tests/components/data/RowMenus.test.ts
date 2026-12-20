import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import PackTable from "../../../src/components/data/PackTable.svelte";
import WorldTable from "../../../src/components/data/WorldTable.svelte";
import { DataFixtures } from "../../../src/fixtures/data";
import { instanceDetailEn } from "../../../src/text/en/instanceDetail";

describe("Row menus", () => {
    it("a world row menu offers export and show in folder and names the world", async () => {
        const onmenu = vi.fn();
        render(WorldTable, { worlds: [DataFixtures.worlds[0]!], text: instanceDetailEn.worlds, menuItems: instanceDetailEn.worldMenu, onmenu });

        await fireEvent.click(screen.getByRole("button", { name: "Actions for Trident Killer" }));
        expect(screen.getByRole("menuitem", { name: "Show in folder" })).toBeInTheDocument();
        await fireEvent.click(screen.getByRole("menuitem", { name: "Export as .mcworld…" }));

        expect(onmenu).toHaveBeenCalledWith(DataFixtures.worlds[0]!.id, "export");
    });

    it("opening the menu does not open the world row", async () => {
        render(WorldTable, { worlds: [DataFixtures.worlds[0]!], text: instanceDetailEn.worlds, menuItems: instanceDetailEn.worldMenu });

        await fireEvent.click(screen.getByRole("button", { name: "Actions for Trident Killer" }));

        expect(screen.getByRole("button", { name: "Show the packs of Trident Killer" })).toHaveAttribute("aria-expanded", "false");
    });

    it("a pack row menu exports by the pack id", async () => {
        const onmenu = vi.fn();
        const pack = DataFixtures.packs[0]!;
        render(PackTable, { packs: [pack], text: instanceDetailEn.packs, menuItems: instanceDetailEn.packMenu, onmenu });

        await fireEvent.click(screen.getByRole("button", { name: `Actions for ${pack.name}` }));
        await fireEvent.click(screen.getByRole("menuitem", { name: "Export as .mcpack…" }));

        expect(onmenu).toHaveBeenCalledWith(pack.id, "export");
    });

    it("without items a table draws no menus", () => {
        render(PackTable, { packs: DataFixtures.packs, text: instanceDetailEn.packs });

        expect(screen.queryByRole("button", { name: /^Actions for/ })).toBeNull();
    });
});
