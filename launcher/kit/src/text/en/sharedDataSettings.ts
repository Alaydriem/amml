import type { SharedDataSettingsScreenText } from "../../screens/SharedDataSettingsScreen";

export const sharedDataSettingsEn: SharedDataSettingsScreenText = {
    folder: {
        heading: "Shared folder",
        note: "Every instance set to Shared reads and writes here.",
        open: "Open",
        stats: {
            worlds: "Worlds",
            resourcePacks: "Resource packs",
            behaviorPacks: "Behavior packs",
            onDisk: "On disk",
        },
    },
    locationsHeading: "Where each instance keeps its worlds",
    location: {
        shared: "Shared",
        own: "Own folder",
    },
    copyInHeading: "Copy worlds into the shared folder",
    copyInNote: "Adds the worlds, resource packs and behavior packs of a folder below to the shared folder.",
    source: {
        copy: "Copy to shared folder",
    },
    worlds: { one: "{count} world", other: "{count} worlds" },
    sourceDetail: "{folder} · {worlds} · {modified}",
    note: "Copying never moves or deletes the source, and never overwrites a world already in the shared folder.",
    copySettings: {
        heading: "Copy mod settings",
        note: "Copy each mod's settings and server maps from one instance to another.",
        open: "Copy mod settings…",
    },
    copyWizard: {
        title: "Copy mod settings",
        step: "Step {current} of {total}",
        fromLabel: "Copy from",
        toLabel: "Copy to",
        sourceLeftOut: "{name} is not listed: it is the source.",
        fromTo: "From {from} → To {to}",
        replaced: "These mods' settings in {to} will be replaced:",
        notCopied: "Not copied:",
        reasons: {
            notInTarget: "Not installed in {to}. Install it, then copy again.",
            notInNewInstanceList: "Not in the new-instance list. Install it, then copy settings.",
            failedToInstall: "It was not installed:",
        },
        nothing: "No mod in both instances has settings to copy.",
        loading: "Reading both instances…",
        back: "Back",
        cancel: "Cancel",
        next: "Next",
        copy: "Copy settings",
    },
};
