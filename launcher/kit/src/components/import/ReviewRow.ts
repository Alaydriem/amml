import type { ImportItem, ImportItemStatus } from "../../model";
import { Template } from "../../text/Template";

export interface ReviewRowText {
    kinds: { resource: string; behavior: string; world: string };
    status: Record<Exclude<ImportItemStatus, "replaces">, string>;
    /** Template with a `{version}` slot: "replaces {version}". */
    replaces: string;
    /** Template with `{size}` and `{mode}` slots: the detail after a world's name. */
    worldDetail: string;
    /** Added after a world whose name is already in the data folder. */
    beside: string;
    /** Template with a `{count}` slot, the label of the replaces warning: "{count} worlds". */
    worldsLabel: string;
    /** The label for exactly one world: "1 world". */
    worldLabel: string;
    /** Template with `{names}`, `{name}` and `{version}` slots: "{names} use {name} {version}.". */
    worldsBody: string;
    /** The same for one world: "{names} uses {name} {version}.". */
    worldBody: string;
    /** Template with a `{count}` slot, after five names: "and {count} more". */
    andMore: string;
    /** What happens to those worlds; the app sets it from the in-game check. */
    worldsAfter: string;
}

export interface ReviewRowProps {
    item: ImportItem;
    text: ReviewRowText;
}

export class ReviewRowRules {
    static readonly NAMES_SHOWN = 5;

    static status(item: ImportItem, text: ReviewRowText): string {
        if (item.status === "replaces") return Template.fill(text.replaces, { version: item.oldVersion ?? "" });
        return text.status[item.status];
    }

    static tone(item: ImportItem): "ok" | "warn" | "faint" {
        if (item.status === "new" || item.status === "new-world") return "ok";
        if (item.status === "replaces") return "warn";
        return "faint";
    }

    /** "A, B, C, D, E and 2 more" */
    static names(worlds: readonly string[], text: ReviewRowText): string {
        const shown = worlds.slice(0, ReviewRowRules.NAMES_SHOWN).join(", ");
        const rest = worlds.length - ReviewRowRules.NAMES_SHOWN;
        return rest > 0 ? `${shown} ${Template.fill(text.andMore, { count: rest })}` : shown;
    }

    static warning(item: ImportItem, text: ReviewRowText): string | undefined {
        if (item.status !== "replaces" || item.worlds.length === 0) return undefined;
        const body = Template.fill(item.worlds.length === 1 ? text.worldBody : text.worldsBody, {
            names: ReviewRowRules.names(item.worlds, text),
            name: item.name,
            version: item.oldVersion ?? "",
        });
        return `${body} ${text.worldsAfter}`;
    }

    static label(item: ImportItem, text: ReviewRowText): string {
        return item.worlds.length === 1 ? text.worldLabel : Template.fill(text.worldsLabel, { count: item.worlds.length });
    }
}
