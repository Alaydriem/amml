import { I18n } from "#lib/i18n/index.ts";
import type { LauncherText } from "@amml/launcher-kit";

// The text of the Stream Deck settings page, with every string through I18n. Without a pack it equals the kit English.
export class StreamDeckSettingsTextSet {
    static build(): LauncherText["streamDeckSettings"] {
        return {
            heading: I18n.t("Stream Deck"),
            allowLabel: I18n.t("Stream Deck access"),
            hubAddress: I18n.t("Hub address"),
            offNote: I18n.t("A Stream Deck cannot reach your games while this is off."),
            copyPairing: I18n.t("Copy pairing text"),
            rotate: I18n.t("Rotate secret"),
            rotateConfirm: {
                title: I18n.t("Rotate the secret?"),
                body: I18n.t("A Stream Deck that is paired now stops working until you pair it again."),
                cancel: I18n.t("Keep it"),
                confirm: I18n.t("Rotate now"),
            },
            defaultHeading: I18n.t("Default instance"),
            defaultLabel: I18n.t("Default instance"),
            defaultNote: I18n.t("The instance that the Default key starts."),
            none: I18n.t("None"),
            missingOption: I18n.t("{name} (missing)"),
            missingNote: I18n.t("The instance \"{name}\" no longer exists. Choose another instance or None."),
        };
    }
}
