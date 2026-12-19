import type { ModCard } from "../model";
import { ModResultRowRules, type ModResultRowText } from "../components/catalog/ModResultRow";
import type { Plural } from "../text/Template";

export interface NewInstanceModsScreenText {
    /** Back link label ("Back"). */
    back: string;
    /** Title with the bold part marked by `**…**`, for example "Choose the default **mods**". */
    title: string;
    /** The line under the title, with bold parts marked by `**…**`: these are the default AMML mods, and other mods can be added after the install. */
    intro: string;
    /** Template with `{current}` and `{total}` slots, for example "Step {current} of {total}". */
    step: string;
    /** Accessible name of the mod list. */
    listLabel: string;
    row: ModResultRowText;
    /** The note of a core mod, for the app to put in `lockedNote` of its card. */
    core: string;
    /** "Create · {count} mod" and "Create · {count} mods". */
    create: Plural;
    /** The Create label while the mods load, with no count ("Create"). */
    createLoading: string;
    /** Accessible name of the list while the mods load. */
    loading: string;
    /** Template with a `{names}` slot: the source mods whose settings a copy will not bring. */
    notCopied: string;
}

export interface NewInstanceModsScreenProps {
    /** The rows to show. A card with `lockedNote` is a core mod; the app sets the note. */
    mods: ModCard[];
    /** Ids of the ticked rows. */
    selected: string[];
    loading: boolean;
    /** False holds Create back, for example while the app builds the instance. */
    canCreate: boolean;
    /** Source mods, by name, whose settings are not copied: the list does not offer them or they are not ticked. */
    notCopied?: string[];
    text: NewInstanceModsScreenText;
    onback?: () => void;
    ontoggle?: (id: string, checked: boolean) => void;
    oncreate?: () => void;
}

export class NewInstanceModsScreenRules {
    /** Ids of every row that is not optional and does not need a newer AMML, in list order. */
    static initial(mods: readonly ModCard[]): string[] {
        return mods.filter((mod) => mod.state !== "needsAmml" && mod.optional !== true).map((mod) => mod.id);
    }

    /**
     * The ticks when the mod settings of another instance are copied: each row the source has, and every locked row.
     * A row that needs a newer AMML is never ticked.
     */
    static fromSource(mods: readonly ModCard[], sourceIds: readonly string[]): string[] {
        return mods
            .filter((mod) => mod.state !== "needsAmml" && (mod.lockedNote !== undefined || sourceIds.includes(mod.id)))
            .map((mod) => mod.id);
    }

    /** The source mods a copy leaves out: each one that is not ticked, in source order, by name. */
    static notCopied(source: readonly { id: string; name: string }[], selected: readonly string[]): string[] {
        return source.filter((mod) => !selected.includes(mod.id)).map((mod) => mod.name);
    }

    /** The selection after a tick; a locked row and a row that needs a newer AMML do not change it. */
    static toggle(mods: readonly ModCard[], selected: readonly string[], id: string, checked: boolean): string[] {
        const mod = mods.find((entry) => entry.id === id);
        if (mod === undefined || mod.lockedNote !== undefined || mod.state === "needsAmml") return [...selected];
        return ModResultRowRules.toggle(selected, id, checked);
    }
}
