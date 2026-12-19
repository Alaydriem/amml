import { I18n } from "#lib/i18n/index.ts";
import type { LauncherText } from "@amml/launcher-kit";

// The text of the shared data settings page, with every string through I18n. Without a pack it equals the kit English.
export class SharedDataSettingsTextSet {
    static build(): LauncherText["sharedDataSettings"] {
        return {
            folder: {
                heading: I18n.t("Shared folder"),
                note: I18n.t("Every instance set to Shared reads and writes here."),
                open: I18n.t("Open"),
                stats: {
                    worlds: I18n.t("Worlds"),
                    resourcePacks: I18n.t("Resource packs"),
                    behaviorPacks: I18n.t("Behavior packs"),
                    onDisk: I18n.t("On disk"),
                },
            },
            locationsHeading: I18n.t("Where each instance keeps its worlds"),
            location: {
                shared: I18n.t("Shared"),
                own: I18n.t("Own folder"),
            },
            copyInHeading: I18n.t("Copy worlds into the shared folder"),
            copyInNote: I18n.t("Adds the worlds, resource packs and behavior packs of a folder below to the shared folder."),
            source: {
                copy: I18n.t("Copy to shared folder"),
            },
            worlds: {
                one: I18n.tn("{count} world", "{count} worlds", 1),
                other: I18n.tn("{count} world", "{count} worlds", 2),
            },
            sourceDetail: I18n.t("{folder} · {worlds} · {modified}"),
            note: I18n.t("Copying never moves or deletes the source, and never overwrites a world already in the shared folder."),
            copySettings: {
                heading: I18n.t("Copy mod settings"),
                note: I18n.t("Copy each mod's settings and server maps from one instance to another."),
                open: I18n.t("Copy mod settings…"),
            },
            copyWizard: {
                title: I18n.t("Copy mod settings"),
                step: I18n.t("Step {current} of {total}"),
                fromLabel: I18n.t("Copy from"),
                toLabel: I18n.t("Copy to"),
                sourceLeftOut: I18n.t("{name} is not listed: it is the source."),
                fromTo: I18n.t("From {from} → To {to}"),
                replaced: I18n.t("These mods' settings in {to} will be replaced:"),
                notCopied: I18n.t("Not copied:"),
                reasons: {
                    notInTarget: I18n.t("Not installed in {to}. Install it, then copy again."),
                    notInNewInstanceList: I18n.t("Not in the new-instance list. Install it, then copy settings."),
                    failedToInstall: I18n.t("It was not installed:"),
                },
                nothing: I18n.t("No mod in both instances has settings to copy."),
                loading: I18n.t("Reading both instances…"),
                back: I18n.t("Back"),
                cancel: I18n.t("Cancel"),
                next: I18n.t("Next"),
                copy: I18n.t("Copy settings"),
            },
        };
    }
}
