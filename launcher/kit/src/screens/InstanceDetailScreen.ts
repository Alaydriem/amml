import type { Snippet } from "svelte";
import type { InstalledMod, Pack, World } from "../model";
import type { ModTableText } from "../components/mods/ModTable";
import { ModTableRules } from "../components/mods/ModTable";
import type { ModTableRowText } from "../components/mods/ModTableRow";
import type { MenuItem } from "../components/primitives/Menu";
import type { DetailTab } from "../components/instances/DetailTabs";
import type { PackTableText } from "../components/data/PackTable";
import type { WorldTableText } from "../components/data/WorldTable";
import type { WhereLineProps } from "../components/data/WhereLine";
import { Template } from "../text/Template";

/** The tab the instance page shows. */
export type InstanceDetailTab = "mods" | "worlds" | "packs";

export interface InstanceDetailScreenText {
    /** Template with `{core}` and `{mods}` slots: "Core · {core} · Mods · {mods}". `mods` counts every mod. */
    sectionLabel: string;
    /** Template with a `{count}` slot: "Update all ({count})". */
    updateAll: string;
    addMod: string;
    columns: ModTableText["columns"];
    tableLabel: string;
    row: ModTableRowText;
    /** Items of the menu of every non-core row. */
    menu: MenuItem[];
    tabs: { label: string; mods: string; worlds: string; packs: string };
    openWorldsFolder: string;
    openPacksFolder: string;
    import: string;
    worlds: WorldTableText;
    packs: PackTableText;
    /** Items of each world row's menu: `export`, `folder`. */
    worldMenu: MenuItem[];
    /** Items of each pack row's menu: `export`, `folder`. */
    packMenu: MenuItem[];
    /** The dashed hint under the worlds and packs lists. */
    dropHint: string;
    /** The search field labels of the worlds and packs tabs; `noWorlds` and `noPacks` have a `{query}` slot. */
    search: { worlds: string; packs: string; noWorlds: string; noPacks: string };
}

export interface InstanceDetailScreenProps {
    mods: InstalledMod[];
    text: InstanceDetailScreenText;
    /** The back link and the instance header (`InstanceHeader`). */
    header: Snippet;
    /** Drawn over the tabs and lists, not the header: the drop overlay. */
    overlay?: Snippet;
    /** A warning above the mod table: a `Callout` that holds its text and then its `Button`. */
    notice?: Snippet;
    /** Default `mods`. */
    tab?: InstanceDetailTab;
    worlds?: World[];
    packs?: Pack[];
    /** The line under the tabs that says where the worlds and packs are. */
    where?: WhereLineProps;
    onupdateall?: () => void;
    onadd?: () => void;
    ontoggle?: (id: string, enabled: boolean) => void;
    onmenu?: (id: string, itemId: string) => void;
    onupdate?: (id: string) => void;
    ontab?: (tab: InstanceDetailTab) => void;
    onopenfolder?: (tab: InstanceDetailTab) => void;
    onimport?: () => void;
    onworldmenu?: (id: string, itemId: string) => void;
    onpackmenu?: (id: string, itemId: string) => void;
    /** The text in the search field of the worlds and packs tabs. */
    query?: string;
    onsearch?: (query: string) => void;
}

export class InstanceDetailScreenRules {
    /** The table text with the counts filled in. */
    static tableText(text: InstanceDetailScreenText, mods: readonly InstalledMod[]): ModTableText {
        const core = mods.filter((mod) => mod.origin === "core").length;
        return {
            sectionLabel: Template.fill(text.sectionLabel, { core, mods: mods.length }),
            updateAll: Template.fill(text.updateAll, { count: ModTableRules.updateCount(mods) }),
            addMod: text.addMod,
            columns: text.columns,
            tableLabel: text.tableLabel,
            row: text.row,
        };
    }

    /** The worlds whose name or folder name holds the query, case ignored; all of them for an empty query. */
    static worldsShown(worlds: readonly World[], query: string): World[] {
        return worlds.filter((world) => InstanceDetailScreenRules.matches(query, world.name, world.id));
    }

    /** The packs whose name holds the query, case ignored; all of them for an empty query. */
    static packsShown(packs: readonly Pack[], query: string): Pack[] {
        return packs.filter((pack) => InstanceDetailScreenRules.matches(query, pack.name));
    }

    private static matches(query: string, ...fields: string[]): boolean {
        const wanted = query.trim().toLocaleLowerCase();
        return wanted === "" || fields.some((field) => field.toLocaleLowerCase().includes(wanted));
    }

    static tabs(text: InstanceDetailScreenText, mods: number, worlds: number, packs: number): DetailTab[] {
        return [
            { id: "mods", label: text.tabs.mods, count: mods },
            { id: "worlds", label: text.tabs.worlds, count: worlds },
            { id: "packs", label: text.tabs.packs, count: packs },
        ];
    }
}
