import { I18n } from "#lib/i18n/index.ts";
import type { LauncherText } from "@amml/launcher-kit";

// The text of the import review, the drop zones and the data notes, with every string through I18n.
export class ImportTextSet {
    static review(): LauncherText["importReview"] {
        return {
            eyebrow: I18n.t("Import into {target}"),
            sharedTag: I18n.t(" · shared data"),
            ownTag: I18n.t(" · own data"),
            filesTitle: I18n.t("{count} files"),
            inThisFile: I18n.t("In this file · {summary}"),
            counts: {
                pack: I18n.t("1 pack"),
                packs: I18n.t("{count} packs"),
                world: I18n.t("1 world"),
                worlds: I18n.t("{count} worlds"),
            },
            importLabel: I18n.t("Import {what}"),
            importWorld: I18n.t("Import world"),
            and: I18n.t("and"),
            skipped: I18n.t("skipped"),
            shared: I18n.t(
                "**Shared data.** These go into {folder}, so {others} get them too. No world changes: turn packs on for a world in the game.",
            ),
            sharedAlone: I18n.t("**Shared data.** These go into {folder}. No world changes: turn packs on for a world in the game."),
            own: I18n.t("**Own data.** These go into this instance's own folder only. No other instance sees them."),
            running: I18n.t(
                "**{name} is running.** It uses the same data folder, so nothing can be written now. Close the game and this dialog updates by itself.",
            ),
            cancel: I18n.t("Cancel"),
            close: I18n.t("Close"),
            back: I18n.t("Back"),
            row: {
                kinds: { resource: I18n.t("Resource"), behavior: I18n.t("Behavior"), world: I18n.t("World") },
                status: {
                    new: I18n.t("new"),
                    "already-there": I18n.t("already there"),
                    "already-there-development": I18n.t("already there (development)"),
                    "stays-in-world": I18n.t("stays in the world"),
                    "new-world": I18n.t("new world"),
                },
                replaces: I18n.t("replaces {version}"),
                worldDetail: I18n.t("{size} · {mode}"),
                beside: I18n.t("added beside"),
                worldsLabel: I18n.t("{count} worlds"),
                worldLabel: I18n.t("1 world"),
                worldsBody: I18n.t("{names} use {name} {version}."),
                worldBody: I18n.t("{names} uses {name} {version}."),
                andMore: I18n.t("and {count} more"),
                worldsAfter: I18n.t("They will use the new version."),
            },
        };
    }

    static chooseTarget(origin: "explorer" | "drop"): LauncherText["chooseTarget"] {
        return {
            eyebrow: origin === "drop" ? I18n.t("Dropped · {count} files") : I18n.t("Opened from Explorer · {count} files"),
            title: I18n.t("Where should these go?"),
            folderLabel: I18n.t("Data folder"),
            ownTag: I18n.t("Own data"),
            running: I18n.t("(running)"),
            note: I18n.t(
                "**Pick a data folder.** Every instance on that folder sees what you import. The next step shows what is in each file. Nothing is written until you confirm.",
            ),
            cancel: I18n.t("Cancel"),
            next: I18n.t("Continue"),
        };
    }

    static dropZone(): LauncherText["dropZone"] {
        return {
            title: I18n.t("Drop to import"),
            hint: I18n.t("Only .mcworld, .mcaddon and .mcpack files can be imported."),
            release: I18n.t("Release to import · {count} files"),
            releaseOne: I18n.t("Release to import · 1 file"),
            into: I18n.t("Into {target}"),
            kinds: { world: I18n.t("World"), pack: I18n.t("Pack"), addon: I18n.t("Add-on") },
            tabs: { world: I18n.t("Worlds tab"), pack: I18n.t("Packs tab"), addon: I18n.t("Packs tab") },
            nothingYet: I18n.t("Nothing is written yet. You see what is inside first."),
        };
    }

    // where a drop on the instance page goes
    static dropScope(shared: boolean, others: string[]): string {
        if (!shared) return I18n.t("They go into this instance's **own folder** only.");
        if (others.length === 0) return I18n.t("They go into **shared data**.");
        if (others.length === 1) return I18n.tf("They go into **shared data**, so {name} gets them too.", { name: others[0] ?? "" });
        return I18n.tf("They go into **shared data**, so {names} get them too.", { names: ImportTextSet.names(others) });
    }

    // the line under the Worlds and Packs tabs
    static where(shared: boolean, tab: "worlds" | "packs", others: string[]): { label: string; body: string } {
        const label = shared ? I18n.t("Shared data.") : I18n.t("Own data.");
        if (tab === "packs") {
            const body = shared
                ? I18n.t("Global packs here are available to every instance on shared data. Turn one on for a world in the game.")
                : I18n.t("Only this instance sees these packs. Turn one on for a world in the game.");
            return { label, body };
        }
        if (!shared) return { label, body: I18n.t("Only this instance sees these worlds.") };
        if (others.length === 0) return { label, body: I18n.t("Every instance on shared data sees these worlds.") };
        if (others.length === 1) return { label, body: I18n.tf("{name} sees these worlds too.", { name: others[0] ?? "" }) };
        return { label, body: I18n.tf("{names} see these worlds too.", { names: ImportTextSet.names(others) }) };
    }

    // "a, b and c"
    static names(list: readonly string[]): string {
        if (list.length <= 1) return list[0] ?? "";
        return I18n.tf("{first} and {last}", { first: list.slice(0, -1).join(", "), last: list[list.length - 1] ?? "" });
    }

    // the notice after a small export; the kit fills `{file}` and `{folder}`
    static exportNotice(): { body: string; showInFolder: string } {
        return { body: I18n.t("Exported **{file}** to {folder}"), showInFolder: I18n.t("Show in folder") };
    }

    // the Instances list while files are dragged over it
    static dropOnList(): { choose: string; here: string; shared: string; ownDetail: string; sharedDetail: string } {
        return {
            choose: I18n.t("Drop on an instance to import into its data, or drop here to choose where."),
            here: I18n.t("Release to import here"),
            shared: I18n.t("Release to import into shared data"),
            ownDetail: I18n.t("Own data folder · only this instance"),
            sharedDetail: I18n.t("Every instance on shared data gets it"),
        };
    }

    static dropZoneList(): LauncherText["dropZoneList"] {
        return {
            title: I18n.t("Drop to import"),
            hint: I18n.t(".mcworld · .mcaddon · .mcpack — you choose the data folder next"),
        };
    }

    // "Imported 1 pack and 1 world"
    static imported(packs: number, worlds: number): string {
        const parts: string[] = [];
        if (packs > 0) parts.push(packs === 1 ? I18n.t("1 pack") : I18n.tf("{count} packs", { count: packs }));
        if (worlds > 0) parts.push(worlds === 1 ? I18n.t("1 world") : I18n.tf("{count} worlds", { count: worlds }));
        return I18n.tf("Imported {what}", { what: parts.join(` ${I18n.t("and")} `) });
    }

    static sharedLabel(): string {
        return I18n.t("Shared data");
    }
}
