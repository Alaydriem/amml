import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import StreamDeckSettingsScreen from "../../src/screens/StreamDeckSettingsScreen.svelte";
import { streamDeckSettingsEn as text } from "../../src/text/en/streamDeckSettings";

const PAIRING = '{"url":"ws://127.0.0.1:28250/controls","secret":"s3cr3t-token","launcher":"C:\\\\a.exe"}';

const on = {
    enabled: true,
    url: "ws://127.0.0.1:28250/controls",
    pairing: PAIRING,
    instances: ["play", "scenes"],
    defaultInstance: "scenes",
    text,
};

const list = () => screen.getByRole("combobox", { name: "Default instance" }) as HTMLSelectElement;
const choices = () => within(list()).getAllByRole("option").map((option) => option.textContent);

describe("StreamDeckSettingsScreen", () => {
    it("with the switch off, shows the note and no address, copy or rotate button", () => {
        render(StreamDeckSettingsScreen, { ...on, enabled: false });

        expect(screen.getByRole("switch", { name: "Stream Deck access" })).toHaveAttribute("aria-checked", "false");
        expect(screen.getByText("A Stream Deck cannot reach your games while this is off.")).toBeInTheDocument();
        expect(screen.queryByText(on.url)).toBeNull();
        expect(screen.queryByRole("button", { name: "Copy pairing text" })).toBeNull();
        expect(screen.queryByRole("button", { name: "Rotate secret" })).toBeNull();
    });

    it("asks for the new state when the switch is pressed", async () => {
        const onenabledchange = vi.fn();
        render(StreamDeckSettingsScreen, { ...on, enabled: false, onenabledchange });

        await fireEvent.click(screen.getByRole("switch", { name: "Stream Deck access" }));

        expect(onenabledchange).toHaveBeenCalledExactlyOnceWith(true);
    });

    it("gives the pairing text to the copy button and never draws the secret", async () => {
        const oncopypairing = vi.fn();
        const { container } = render(StreamDeckSettingsScreen, { ...on, oncopypairing });

        await fireEvent.click(screen.getByRole("button", { name: "Copy pairing text" }));

        expect(oncopypairing).toHaveBeenCalledExactlyOnceWith(PAIRING);
        expect(container.ownerDocument.body.innerHTML).not.toContain("s3cr3t-token");
    });

    it("rotates only after the confirm", async () => {
        const onrotate = vi.fn();
        render(StreamDeckSettingsScreen, { ...on, onrotate });

        await fireEvent.click(screen.getByRole("button", { name: "Rotate secret" }));
        expect(onrotate).not.toHaveBeenCalled();
        await fireEvent.click(screen.getByRole("button", { name: text.rotateConfirm.confirm }));

        expect(onrotate).toHaveBeenCalledOnce();
    });

    it("lists None and every instance, with the saved default chosen", () => {
        render(StreamDeckSettingsScreen, on);

        expect(choices()).toEqual(["None", "play", "scenes"]);
        expect(list().value).toBe("scenes");
    });

    it("answers None with null and a name with the name", async () => {
        const ondefaultchange = vi.fn();
        render(StreamDeckSettingsScreen, { ...on, ondefaultchange });

        await fireEvent.change(list(), { target: { value: "play" } });
        await fireEvent.change(list(), { target: { value: "" } });

        expect(ondefaultchange.mock.calls).toEqual([["play"], [null]]);
    });

    it("says that the saved default no longer exists and keeps it chosen", () => {
        render(StreamDeckSettingsScreen, { ...on, defaultInstance: "old" });

        expect(screen.getByText('The instance "old" no longer exists. Choose another instance or None.')).toBeInTheDocument();
        expect(choices()).toEqual(["None", "old (missing)", "play", "scenes"]);
        expect(list().value).toBe("old");
    });

    it("draws no instance list before the instances are read", () => {
        render(StreamDeckSettingsScreen, { ...on, instances: null });

        expect(screen.queryByRole("combobox")).toBeNull();
        expect(screen.queryByText(/no longer exists/)).toBeNull();
    });
});
