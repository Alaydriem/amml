import type { NewInstanceModsScreenText } from "../../screens/NewInstanceModsScreen";

export const newInstanceModsEn: NewInstanceModsScreenText = {
    back: "Back",
    title: "Choose the default **mods**",
    intro: "These are the **default AMML mods** for the new instance. Untick the ones you do not want, and tick the optional ones you want. You can add other mods from the catalog after the instance is installed.",
    step: "Step {current} of {total}",
    listLabel: "Mods for the new instance",
    row: {
        installed: "Installed",
        update: "Update",
        select: "Select {title}",
    },
    core: "Core, always installed",
    create: { one: "Create · {count} mod", other: "Create · {count} mods" },
    createLoading: "Create",
    loading: "Loading mods",
    notCopied:
        "Settings not copied for {names}: they are not in this list or not ticked. Install them later, then use Settings → Shared data → Copy mod settings.",
};
