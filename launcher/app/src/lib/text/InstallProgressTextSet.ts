import { I18n } from "#lib/i18n/index.ts";
import type { LauncherText } from "@amml/launcher-kit";

// The text of the install progress screen, with every string through I18n. Without a pack it equals the kit English.
// An import and an export use the same screen with their own words.
export class InstallProgressTextSet {
    static build(kind: string | null = null): LauncherText["installProgress"] {
        const base = InstallProgressTextSet.install();
        if (kind === "import") {
            return {
                ...base,
                title: I18n.t("Importing into **{name}**"),
                failedTitle: I18n.t("Could not import into **{name}**"),
                stepsLabel: I18n.t("Import steps"),
                readout: { ...base.readout, progressLabel: I18n.t("Import progress") },
                warning: I18n.t("**The files are written now.** Do not start Minecraft on this data folder until the import ends."),
                restored: I18n.t("**Nothing was written.** The data folder is as it was."),
                cancel: I18n.t("Cancel import"),
            };
        }
        if (kind === "export") {
            return {
                ...base,
                title: I18n.t("Exporting from **{name}**"),
                failedTitle: I18n.t("Could not export from **{name}**"),
                stepsLabel: I18n.t("Export steps"),
                readout: { ...base.readout, progressLabel: I18n.t("Export progress") },
                warning: I18n.t("**The file is written now.** Leave the game closed until the export ends."),
                restored: I18n.t("**No file was left behind.** The world and packs are unchanged."),
                cancel: I18n.t("Cancel export"),
            };
        }
        return base;
    }

    // the name in the title: an import names its data folder ("shared data" or the instance), others their instance
    static name(kind: string, titleName: string): string {
        if (kind !== "import") return titleName;
        if (titleName === "shared") return I18n.t("shared data");
        return titleName.startsWith("own:") ? titleName.slice("own:".length) : titleName;
    }

    private static install(): LauncherText["installProgress"] {
        return {
            back: I18n.t("Instances"),
            title: I18n.t("Creating **{name}**"),
            failedTitle: I18n.t("Could not create **{name}**"),
            stepsLabel: I18n.t("Install steps"),
            steps: {
                done: I18n.t("Done"),
                active: I18n.t("In progress"),
                waiting: I18n.t("Waiting"),
                failed: I18n.t("Failed"),
            },
            step: I18n.t("Step {current} of {total}"),
            stopped: I18n.t("Stopped at step {current} of {total}"),
            readout: {
                progressLabel: I18n.t("Download progress"),
                timeLeft: I18n.t("about {time} left"),
                separator: I18n.tc("separator", " · "),
            },
            warning: I18n.t("**AMML is creating your new instance. Do not start Minecraft from the Store during this install.** This may take a minute or two to complete."),
            restored: I18n.t("**Your Store version was put back.** It starts as before. No instance folder was made."),
            cancel: I18n.t("Cancel install"),
            retry: I18n.t("Try again"),
            showLog: I18n.t("Show log"),
        };
    }
}
