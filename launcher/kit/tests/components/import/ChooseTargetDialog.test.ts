import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import ChooseTargetDialog from "../../../src/components/import/ChooseTargetDialog.svelte";
import { ImportFixtures } from "../../../src/fixtures/importReview";
import { chooseTargetEn } from "../../../src/text/en/importReview";

const files = ["better-tools-2.4.mcaddon", "skyblock-classic.mcworld"];

describe("ChooseTargetDialog", () => {
    it("continue disabled until a target is picked", async () => {
        const onchange = vi.fn();
        render(ChooseTargetDialog, { inline: true, files, targets: ImportFixtures.targets, value: null, text: chooseTargetEn, onchange });

        expect(screen.getByRole("button", { name: "Continue" })).toBeDisabled();
        await fireEvent.click(screen.getByRole("radio", { name: /1\.26\.52\.3-prores/ }));

        expect(onchange).toHaveBeenCalledExactlyOnceWith("1.26.52.3-prores");
    });

    it("continue is on once a target is picked", async () => {
        const onnext = vi.fn();
        render(ChooseTargetDialog, { inline: true, files, targets: ImportFixtures.targets, value: "shared", text: chooseTargetEn, onnext });

        await fireEvent.click(screen.getByRole("button", { name: "Continue" }));

        expect(onnext).toHaveBeenCalledOnce();
        expect(screen.getByRole("radio", { name: /Shared data/ })).toHaveAttribute("aria-checked", "true");
    });

    it("shared row lists its instances and running ones", () => {
        render(ChooseTargetDialog, { inline: true, files, targets: ImportFixtures.targets, value: null, text: chooseTargetEn });

        const shared = screen.getByRole("radio", { name: /Shared data/ });
        expect(shared).toHaveTextContent("1.26.60.05, 1.26.60.05-scenes (running)");
        expect(screen.getByText("Opened from Explorer · 2 files")).toBeInTheDocument();
    });

    it("own row shows own data tag and path", () => {
        render(ChooseTargetDialog, { inline: true, files, targets: ImportFixtures.targets, value: null, text: chooseTargetEn });

        const own = screen.getByRole("radio", { name: /1\.26\.52\.3-prores/ });
        expect(own).toHaveTextContent("Own data");
        expect(own).toHaveTextContent("%LOCALAPPDATA%\\amml\\instances\\1.26.52.3-prores");
    });
});
