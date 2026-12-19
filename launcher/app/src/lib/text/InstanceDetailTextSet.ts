import { I18n } from "#lib/i18n/index.ts";
import type { LauncherText } from "@amml/launcher-kit";

// The text of the instance detail screen, with every string through I18n. Without a pack it equals the kit English.
export class InstanceDetailTextSet {
    static build(): LauncherText["instanceDetail"] {
        return {
            sectionLabel: I18n.t("Core · {core} · Mods · {mods}"),
            updateAll: I18n.t("Update all ({count})"),
            addMod: I18n.t("Add a mod"),
            columns: {
                on: I18n.t("On"),
                name: I18n.t("Name"),
                installed: I18n.t("Installed"),
                available: I18n.t("Available"),
                state: I18n.t("Status"),
                actions: I18n.t("Actions"),
            },
            tableLabel: I18n.t("Mods in this instance"),
            row: {
                coreTag: I18n.t("Core"),
                upToDate: I18n.t("Up to date"),
                update: I18n.t("Update"),
                unofficial: I18n.t("Unofficial"),
                localBuild: I18n.t("Local build"),
                noVersion: I18n.tc("separator", "—"),
                toggleLabel: I18n.t("Turn {title} on or off"),
                menuLabel: I18n.t("Actions for {title}"),
                subline: I18n.t("{id} · {note}"),
            },
            menu: [
                {
                    id: "folder",
                    label: I18n.t("Show in folder"),
                },
                {
                    id: "remove",
                    label: I18n.t("Remove"),
                    tone: "fault",
                },
            ],
            tabs: { label: I18n.t("Instance contents"), mods: I18n.t("Mods"), worlds: I18n.t("Worlds"), packs: I18n.t("Packs") },
            openWorldsFolder: I18n.t("Open worlds folder"),
            openPacksFolder: I18n.t("Open packs folder"),
            import: I18n.t("Import"),
            worlds: {
                columns: {
                    world: I18n.t("World"),
                    resourcePacks: I18n.t("Res packs"),
                    behaviorPacks: I18n.t("Beh packs"),
                    lastPlayed: I18n.t("Last played"),
                },
                tableLabel: I18n.t("Worlds in this data folder"),
                row: {
                    subline: I18n.t("{id} · {mode} · {size}"),
                    couldNotRead: I18n.t("could not read"),
                    noTime: I18n.tc("separator", "—"),
                    expandLabel: I18n.t("Show the packs of {name}"),
                    menuLabel: I18n.t("Actions for {name}"),
                    kinds: { resource: I18n.t("Resource"), behavior: I18n.t("Behavior") },
                    where: {
                        global: I18n.t("global pack"),
                        development: I18n.t("development pack"),
                        world: I18n.t("inside this world"),
                        missing: I18n.t("missing"),
                    },
                },
            },
            packs: {
                columns: { pack: I18n.t("Pack"), kind: I18n.t("Kind"), version: I18n.t("Version"), where: I18n.t("Where") },
                tableLabel: I18n.t("Packs in this data folder"),
                row: {
                    kinds: { resource: I18n.t("Resource"), behavior: I18n.t("Behavior") },
                    where: { global: I18n.t("Global"), development: I18n.t("Development") },
                    usedBy: I18n.t("used by {count} worlds"),
                    usedByOne: I18n.t("used by 1 world"),
                    couldNotRead: I18n.t("could not read"),
                    noVersion: I18n.tc("separator", "—"),
                    menuLabel: I18n.t("Actions for {name}"),
                },
            },
            worldMenu: [
                { id: "export", label: I18n.t("Export as .mcworld…") },
                { id: "folder", label: I18n.t("Show in folder") },
            ],
            packMenu: [
                { id: "export", label: I18n.t("Export as .mcpack…") },
                { id: "folder", label: I18n.t("Show in folder") },
            ],
            dropHint: I18n.t("Drop .mcworld, .mcpack or .mcaddon files anywhere on this page to import them."),
            search: {
                worlds: I18n.t("Search worlds"),
                packs: I18n.t("Search packs"),
                noWorlds: I18n.t("No worlds match “{query}”."),
                noPacks: I18n.t("No packs match “{query}”."),
            },
        };
    }
}
