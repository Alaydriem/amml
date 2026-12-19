import { I18n } from "#lib/i18n/index.ts";
import type { LauncherText } from "@amml/launcher-kit";

// The text of the mod step of the new instance screen, with every string through I18n. Without a pack it equals the kit English.
export class NewInstanceModsTextSet {
    static build(): LauncherText["newInstanceMods"] {
        return {
            back: I18n.t("Back"),
            title: I18n.t("Choose the default **mods**"),
            intro: I18n.t(
                "These are the **default AMML mods** for the new instance. Untick the ones you do not want, and tick the optional ones you want. You can add other mods from the catalog after the instance is installed.",
            ),
            step: I18n.t("Step {current} of {total}"),
            listLabel: I18n.t("Mods for the new instance"),
            row: {
                installed: I18n.t("Installed"),
                update: I18n.t("Update"),
                select: I18n.t("Select {title}"),
            },
            core: I18n.t("Core, always installed"),
            create: {
                one: I18n.tn("Create · {count} mod", "Create · {count} mods", 1),
                other: I18n.tn("Create · {count} mod", "Create · {count} mods", 2),
            },
            createLoading: I18n.t("Create"),
            loading: I18n.t("Loading mods"),
            notCopied: I18n.t(
                "Settings not copied for {names}: they are not in this list or not ticked. Install them later, then use Settings → Shared data → Copy mod settings.",
            ),
        };
    }
}
