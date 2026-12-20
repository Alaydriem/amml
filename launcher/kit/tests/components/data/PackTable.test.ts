import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import PackTable from "../../../src/components/data/PackTable.svelte";
import { DataFixtures } from "../../../src/fixtures/data";
import { instanceDetailEn } from "../../../src/text/en/instanceDetail";

const text = instanceDetailEn.packs;

describe("PackTable", () => {
    it("pack where shows Global, Development or world name", () => {
        render(PackTable, { packs: DataFixtures.packs, text });

        const rows = screen.getAllByRole("row").slice(1);
        const where = rows.map((row) => row.lastElementChild?.textContent?.trim());
        expect(where).toEqual([
            "Global",
            "Global",
            "Global",
            "Development",
            "Trident Killer",
            "Skyblock Classic",
            "Global",
        ]);
    });

    it("says how many worlds use a pack, and could not read for a broken one", () => {
        render(PackTable, { packs: DataFixtures.packs, text });

        expect(screen.getByText("used by 2 worlds")).toBeInTheDocument();
        expect(screen.getByText("could not read")).toBeInTheDocument();
    });
});
