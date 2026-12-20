import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import DropZone from "../../../src/components/import/DropZone.svelte";
import { DropZoneRules } from "../../../src/components/import/DropZone";
import { dropZoneEn } from "../../../src/text/en/importReview";

const files = [
    { name: "Tree Farm Rusty's.mcworld", kind: "world" as const },
    { name: "glazed_numbers_pbr.mcpack", kind: "pack" as const },
];

describe("DropZone", () => {
    it("names the target, each file with its tab, and where they go", () => {
        render(DropZone, { props: { active: true, text: dropZoneEn, target: "1.26.60.05", files, scope: "They go into shared data." } });

        expect(screen.getByText("Release to import · 2 files")).toBeInTheDocument();
        expect(screen.getByText("Into 1.26.60.05")).toBeInTheDocument();
        expect(screen.getByText("Tree Farm Rusty's.mcworld")).toBeInTheDocument();
        expect(screen.getByText("Worlds tab")).toBeInTheDocument();
        expect(screen.getByText("Packs tab")).toBeInTheDocument();
        expect(screen.getByText("They go into shared data.")).toBeInTheDocument();
        expect(screen.getByText("Nothing is written yet. You see what is inside first.")).toBeInTheDocument();
    });

    it("without importable files it shows the accepted types", () => {
        render(DropZone, { props: { active: true, text: dropZoneEn, target: "1.26.60.05", files: [] } });

        expect(screen.getByText("Only .mcworld, .mcaddon and .mcpack files can be imported.")).toBeInTheDocument();
        expect(screen.queryByText(/Into/)).toBeNull();
    });

    it("draws nothing while no file is dragged", () => {
        render(DropZone, { props: { active: false, text: dropZoneEn, target: "x", files } });

        expect(screen.queryByRole("status")).toBeNull();
    });

    it("reads the kind from the extension in any case", () => {
        expect(DropZoneRules.kind("C:\\a\\B.MCWORLD")).toBe("world");
        expect(DropZoneRules.kind("b.mcpack")).toBe("pack");
        expect(DropZoneRules.kind("c.McAddon")).toBe("addon");
        expect(DropZoneRules.kind("d.zip")).toBeNull();
        expect(DropZoneRules.release(dropZoneEn, 1)).toBe("Release to import · 1 file");
    });
});
