import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import WhereLine from "../../../src/components/data/WhereLine.svelte";

describe("WhereLine", () => {
    it("shows the bold label, the sentence and the folder", () => {
        render(WhereLine, { text: { label: "Own data.", body: "Only this instance sees these worlds." }, folder: "C:\\amml\\instances\\one" });

        expect(screen.getByText("Own data.").tagName).toBe("STRONG");
        expect(screen.getByText(/Only this instance sees these worlds/)).toBeInTheDocument();
        expect(screen.getByText("C:\\amml\\instances\\one")).toHaveAttribute("title", "C:\\amml\\instances\\one");
    });
});
