import type { AgentsSettingsScreenText } from "../../screens/AgentsSettingsScreen";

export const agentsSettingsEn: AgentsSettingsScreenText = {
    heading: "Agents",
    allowLabel: "Allow agents",
    hubAddress: "Hub address",
    offNote: "Agents cannot reach your games while this is off.",
    copyCommand: "Copy pairing command",
    copyJson: "Copy JSON",
    rotate: "Rotate secret",
    rotateConfirm: {
        title: "Rotate the secret?",
        body: "Agents that are paired now stop working until you pair them again.",
        cancel: "Keep it",
        confirm: "Rotate now",
    },
};
