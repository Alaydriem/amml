import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import AgentsSettingsScreen from "../../src/screens/AgentsSettingsScreen.svelte";
import { agentsSettingsEn } from "../../src/text/en/agentsSettings";

const SECRET_COMMAND = "claude mcp add amml http://127.0.0.1:28250/mcp --header 'Authorization: Bearer s3cr3t-token'";
const SECRET_JSON = '{"mcpServers":{"amml":{"url":"http://127.0.0.1:28250/mcp","headers":{"Authorization":"Bearer s3cr3t-token"}}}}';

const on = {
    enabled: true,
    pairingCommand: SECRET_COMMAND,
    pairingJson: SECRET_JSON,
    text: agentsSettingsEn,
};

describe("AgentsSettingsScreen", () => {
    it("with the switch off, shows the note and hides the copy and rotate buttons", () => {
        render(AgentsSettingsScreen, { enabled: false, text: agentsSettingsEn });

        expect(screen.getByRole("switch", { name: "Allow agents" })).toHaveAttribute("aria-checked", "false");
        expect(screen.getByText("Agents cannot reach your games while this is off.")).toBeInTheDocument();
        expect(screen.queryByRole("button", { name: "Copy pairing command" })).toBeNull();
        expect(screen.queryByRole("button", { name: "Copy JSON" })).toBeNull();
        expect(screen.queryByRole("button", { name: "Rotate secret" })).toBeNull();
    });

    it("with the switch on, shows the copy and rotate buttons and no off note", () => {
        render(AgentsSettingsScreen, on);

        expect(screen.getByRole("switch", { name: "Allow agents" })).toHaveAttribute("aria-checked", "true");
        expect(screen.getByRole("button", { name: "Copy pairing command" })).toBeInTheDocument();
        expect(screen.getByRole("button", { name: "Copy JSON" })).toBeInTheDocument();
        expect(screen.getByRole("button", { name: "Rotate secret" })).toBeInTheDocument();
        expect(screen.queryByText("Agents cannot reach your games while this is off.")).toBeNull();
    });

    it("shows the hub address while the switch is on and hides it while off", () => {
        const url = "http://127.0.0.1:28250/mcp";
        const shown = render(AgentsSettingsScreen, { ...on, hubUrl: url });

        expect(screen.getByText("Hub address")).toBeInTheDocument();
        expect(screen.getByText(url)).toBeInTheDocument();
        shown.unmount();

        render(AgentsSettingsScreen, { enabled: false, hubUrl: url, text: agentsSettingsEn });

        expect(screen.queryByText("Hub address")).toBeNull();
        expect(screen.queryByText(url)).toBeNull();
    });

    it("asks for the new state when the switch is pressed", async () => {
        const onenabledchange = vi.fn();
        render(AgentsSettingsScreen, { enabled: false, text: agentsSettingsEn, onenabledchange });

        await fireEvent.click(screen.getByRole("switch", { name: "Allow agents" }));

        expect(onenabledchange).toHaveBeenCalledExactlyOnceWith(true);
    });

    it("passes the pairing text to the copy handlers and never draws it", async () => {
        const oncopycommand = vi.fn();
        const oncopyjson = vi.fn();
        const { container } = render(AgentsSettingsScreen, { ...on, oncopycommand, oncopyjson });

        await fireEvent.click(screen.getByRole("button", { name: "Copy pairing command" }));
        await fireEvent.click(screen.getByRole("button", { name: "Copy JSON" }));

        expect(oncopycommand).toHaveBeenCalledExactlyOnceWith(SECRET_COMMAND);
        expect(oncopyjson).toHaveBeenCalledExactlyOnceWith(SECRET_JSON);
        expect(container.ownerDocument.body.innerHTML).not.toContain("s3cr3t-token");
        expect(container.ownerDocument.body.textContent).not.toContain("Bearer");
    });

    it("asks before it rotates and rotates only after the confirm", async () => {
        const onrotate = vi.fn();
        render(AgentsSettingsScreen, { ...on, onrotate });

        await fireEvent.click(screen.getByRole("button", { name: "Rotate secret" }));

        expect(onrotate).not.toHaveBeenCalled();
        expect(screen.getByText("Agents that are paired now stop working until you pair them again.")).toBeInTheDocument();

        await fireEvent.click(screen.getByRole("button", { name: agentsSettingsEn.rotateConfirm.confirm }));

        expect(onrotate).toHaveBeenCalledOnce();
        expect(screen.queryByText("Agents that are paired now stop working until you pair them again.")).toBeNull();
    });

    it("does not rotate when the confirm is cancelled", async () => {
        const onrotate = vi.fn();
        render(AgentsSettingsScreen, { ...on, onrotate });

        await fireEvent.click(screen.getByRole("button", { name: "Rotate secret" }));
        await fireEvent.click(screen.getByRole("button", { name: agentsSettingsEn.rotateConfirm.cancel }));

        expect(onrotate).not.toHaveBeenCalled();
        expect(screen.queryByText("Agents that are paired now stop working until you pair them again.")).toBeNull();
    });
});
