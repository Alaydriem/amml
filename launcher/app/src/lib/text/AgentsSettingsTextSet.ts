import { I18n } from "#lib/i18n/index.ts";
import type { LauncherText } from "@amml/launcher-kit";

// The text of the agents settings page, with every string through I18n. Without a pack it equals the kit English.
export class AgentsSettingsTextSet {
    static build(): LauncherText["agentsSettings"] {
        return {
            heading: I18n.t("Agents"),
            allowLabel: I18n.t("Allow agents"),
            hubAddress: I18n.t("Hub address"),
            offNote: I18n.t("Agents cannot reach your games while this is off."),
            copyCommand: I18n.t("Copy pairing command"),
            copyJson: I18n.t("Copy JSON"),
            rotate: I18n.t("Rotate secret"),
            rotateConfirm: {
                title: I18n.t("Rotate the secret?"),
                body: I18n.t("Agents that are paired now stop working until you pair them again."),
                cancel: I18n.t("Keep it"),
                confirm: I18n.t("Rotate now"),
            },
        };
    }
}
