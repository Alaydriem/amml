import type { Pack, PackWhere } from "../../model";
import { Template } from "../../text/Template";
import type { MenuItem } from "../primitives/Menu";

export interface PackRowText {
    kinds: { resource: string; behavior: string };
    /** Where-column text for a global and a development pack; a pack inside a world shows the world name. */
    where: Record<Exclude<PackWhere, "world">, string>;
    /** Template with a `{count}` slot: "used by {count} worlds". */
    usedBy: string;
    /** The same for exactly one world: "used by 1 world". */
    usedByOne: string;
    /** Shown for a pack whose manifest cannot be read. */
    couldNotRead: string;
    noVersion: string;
    /** Template with a `{name}` slot: the accessible name of the row's menu button. */
    menuLabel: string;
}

export interface PackRowProps {
    pack: Pack;
    text: PackRowText;
    menuItems?: MenuItem[];
    onmenu?: (id: string, itemId: string) => void;
}

export class PackRowRules {
    static where(pack: Pack, text: PackRowText): string {
        return pack.where === "world" ? (pack.worldName ?? "") : text.where[pack.where];
    }

    static subline(pack: Pack, text: PackRowText): string {
        if (!pack.readable) return text.couldNotRead;
        return pack.usedBy === 1 ? text.usedByOne : Template.fill(text.usedBy, { count: pack.usedBy });
    }
}
