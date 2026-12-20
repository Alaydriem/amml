import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import ImportReviewDialog from "../../../src/components/import/ImportReviewDialog.svelte";
import { ImportFixtures } from "../../../src/fixtures/importReview";
import { importReviewEn } from "../../../src/text/en/importReview";

const text = importReviewEn;

describe("ImportReviewDialog", () => {
    it("primary names what is written", async () => {
        const onconfirm = vi.fn();
        render(ImportReviewDialog, { inline: true, review: ImportFixtures.several, text, onconfirm });

        await fireEvent.click(screen.getByRole("button", { name: "Import 2 packs and 1 world" }));

        expect(onconfirm).toHaveBeenCalledOnce();
        expect(screen.getByRole("heading", { name: "3 files" })).toBeInTheDocument();
    });

    it("primary disabled when nothing would change", () => {
        const review = {
            ...ImportFixtures.addon,
            files: [{ name: "tools.mcpack", items: [{ ...ImportFixtures.toolsNew, status: "already-there" as const }] }],
            packs: 0,
            worlds: 0,
        };
        render(ImportReviewDialog, { inline: true, review, text });

        expect(screen.getByRole("button", { name: /^Import/ })).toBeDisabled();
        expect(screen.getByText("already there")).toBeInTheDocument();
    });

    it("primary disabled while running and reason shown", () => {
        render(ImportReviewDialog, { inline: true, review: ImportFixtures.running, text });

        expect(screen.getByRole("button", { name: "Import 2 packs" })).toBeDisabled();
        expect(screen.getByText(/is running\./)).toBeInTheDocument();
        expect(screen.getByText(/1\.26\.60\.05-scenes/)).toBeInTheDocument();
    });

    it("replaces row lists up to five worlds then and N more", () => {
        const many = ["A", "B", "C", "D", "E", "F", "G"];
        const review = {
            ...ImportFixtures.addon,
            files: [{ name: "tools.mcpack", items: [{ ...ImportFixtures.toolsReplaces, worlds: many }] }],
            packs: 1,
        };
        render(ImportReviewDialog, { inline: true, review, text });

        expect(screen.getByText("7 worlds")).toBeInTheDocument();
        expect(screen.getByText(/^A, B, C, D, E and 2 more use Better Tools 2\.3\.1\./)).toBeInTheDocument();
        expect(screen.getByText("replaces 2.3.1")).toBeInTheDocument();
    });

    it("refused file shows reason and others stay", () => {
        render(ImportReviewDialog, { inline: true, review: ImportFixtures.several, text });

        expect(screen.getByText("Not a valid .mcpack: there is no manifest.json in it.")).toBeInTheDocument();
        expect(screen.getByText("Skyblock Classic")).toBeInTheDocument();
        expect(screen.getByRole("button", { name: "Import 2 packs and 1 world" })).toBeEnabled();
    });

    it("back button only when given", async () => {
        const onback = vi.fn();
        const { unmount } = render(ImportReviewDialog, { inline: true, review: ImportFixtures.addon, text });
        expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
        expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
        unmount();

        render(ImportReviewDialog, { inline: true, review: ImportFixtures.addon, text, back: true, onback });
        await fireEvent.click(screen.getByRole("button", { name: "Back" }));

        expect(onback).toHaveBeenCalledOnce();
    });

    it("a file with only refused content shows one Close button", () => {
        render(ImportReviewDialog, { inline: true, review: ImportFixtures.invalid, text });

        expect(screen.getAllByRole("button").map((button) => button.textContent?.trim())).toEqual(["Close"]);
    });
});
