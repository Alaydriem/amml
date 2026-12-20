import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import ExportNotice from "../../../src/components/import/ExportNotice.svelte";
import { exportNoticeEn } from "../../../src/text/en/importReview";

describe("ExportNotice", () => {
    it("names the file in bold and the folder, and opens the folder", async () => {
        const onshow = vi.fn();
        render(ExportNotice, { text: exportNoticeEn, file: "Faithful 32x.mcpack", folder: "Downloads", onshow });

        expect(screen.getByText("Faithful 32x.mcpack").tagName).toBe("STRONG");
        expect(screen.getByRole("status")).toHaveTextContent("Exported Faithful 32x.mcpack to Downloads");
        await fireEvent.click(screen.getByRole("button", { name: "Show in folder" }));

        expect(onshow).toHaveBeenCalledOnce();
    });
});
