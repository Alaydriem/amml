import type { StreamDeckSettingsScreenText } from "../../screens/StreamDeckSettingsScreen";

export const streamDeckSettingsEn: StreamDeckSettingsScreenText = {
    heading: "Stream Deck",
    allowLabel: "Stream Deck access",
    hubAddress: "Hub address",
    offNote: "A Stream Deck cannot reach your games while this is off.",
    copyPairing: "Copy pairing text",
    rotate: "Rotate secret",
    rotateConfirm: {
        title: "Rotate the secret?",
        body: "A Stream Deck that is paired now stops working until you pair it again.",
        cancel: "Keep it",
        confirm: "Rotate now",
    },
    defaultHeading: "Default instance",
    defaultLabel: "Default instance",
    defaultNote: "The instance that the Default key starts.",
    none: "None",
    missingOption: "{name} (missing)",
    missingNote: "The instance \"{name}\" no longer exists. Choose another instance or None.",
};
