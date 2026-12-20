import type { World, WorldPackWhere } from "../../model";
import type { MenuItem } from "../primitives/Menu";
import { Template } from "../../text/Template";

export interface WorldRowText {
    /** Template with `{id}`, `{mode}` and `{size}` slots: "{id} · {mode} · {size}". */
    subline: string;
    /** Shown for a world folder without a `level.dat`. */
    couldNotRead: string;
    /** Shown when a world has never been played. */
    noTime: string;
    /** Template with a `{name}` slot: the accessible name of the button that opens a row. */
    expandLabel: string;
    kinds: { resource: string; behavior: string };
    where: Record<WorldPackWhere, string>;
    /** Template with a `{name}` slot: the accessible name of the row's menu button. */
    menuLabel: string;
}

export interface WorldRowProps {
    world: World;
    text: WorldRowText;
    open: boolean;
    /** The row's menu (Export, Show in folder); none draws no menu. */
    menuItems?: MenuItem[];
    ontoggle?: (id: string) => void;
    onmenu?: (id: string, itemId: string) => void;
}

export class WorldRowRules {
    static subline(world: World, text: WorldRowText): string {
        if (!world.readable) return `${world.id} · ${text.couldNotRead}`;
        const parts = Template.fill(text.subline, { id: world.id, mode: world.mode ?? "", size: world.size });
        return parts.replace(/ · {2}· /g, " · ").replace(/ · $/, "");
    }

    static counts(world: World): { resource: number; behavior: number } {
        return {
            resource: world.packs.filter((pack) => pack.kind === "resource").length,
            behavior: world.packs.filter((pack) => pack.kind === "behavior").length,
        };
    }
}
