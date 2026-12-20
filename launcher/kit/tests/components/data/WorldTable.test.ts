import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import WorldTable from "../../../src/components/data/WorldTable.svelte";
import { DataFixtures } from "../../../src/fixtures/data";
import { instanceDetailEn } from "../../../src/text/en/instanceDetail";

const text = instanceDetailEn.worlds;

describe("WorldTable", () => {
    it("world row opens to list its packs", async () => {
        render(WorldTable, { worlds: DataFixtures.worlds, text });
        expect(screen.queryByText("Trident Killer RP")).toBeNull();

        await fireEvent.click(screen.getByRole("button", { name: "Show the packs of Trident Killer" }));

        expect(screen.getByText("Trident Killer RP")).toBeInTheDocument();
        expect(screen.getAllByText("inside this world")).toHaveLength(2);
        expect(screen.getByText("global pack")).toBeInTheDocument();
        expect(screen.getByRole("button", { name: "Show the packs of Trident Killer" })).toHaveAttribute("aria-expanded", "true");
    });

    it("missing pack shows missing", async () => {
        render(WorldTable, { worlds: DataFixtures.worlds, text });

        await fireEvent.click(screen.getByRole("button", { name: "Show the packs of Redstone Lab" }));

        expect(screen.getByText("missing")).toBeInTheDocument();
        expect(screen.getByText("development pack")).toBeInTheDocument();
    });

    it("unreadable world shows could not read", () => {
        render(WorldTable, { worlds: [DataFixtures.broken], text });

        expect(screen.getByText("brokenWorld= · could not read")).toBeInTheDocument();
    });

    it("counts resource and behavior packs per world", () => {
        render(WorldTable, { worlds: [DataFixtures.worlds[0]!], text });

        const cells = screen.getAllByRole("cell").map((cell) => cell.textContent?.trim());
        expect(cells).toContain("2");
        expect(cells).toContain("1");
    });
});
