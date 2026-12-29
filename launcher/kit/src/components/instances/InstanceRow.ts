import type { Instance } from "../../model";
import { Template, type Plural } from "../../text/Template";
import type { MenuItem } from "../primitives/Menu";

export interface InstanceRowText {
    /** Column labels. */
    game: string;
    amml: string;
    mods: string;
    launch: string;
    running: string;
    upToDate: string;
    /** Badge next to the AMML version of a local build. */
    localBuild: string;
    /** Update count, for example "{count} update" and "{count} updates". */
    updates: Plural;
    /** Template with `{data}` and `{activity}` slots, for example "{data} · {activity}". */
    activityLine: string;
    dataShared: string;
    dataOwn: string;
    /** Accessible name of the row menu button. */
    menuLabel: string;
    /** Tag beside the name of the default instance. */
    defaultTag: string;
}

export interface InstanceRowProps {
    instance: Instance;
    text: InstanceRowText;
    /** Items of the row menu. Of `set-default` and `clear-default` only the one that fits the instance shows. */
    menuItems: MenuItem[];
    /** Draws the Launch button filled. The list sets it on the default instance's row, else on its first row. */
    emphasis?: boolean;
    /** Not called for a running instance: the row shows a status in place of the Launch button. */
    onlaunch?: (id: string) => void;
    /** The name and tile were pressed: open the instance. */
    onopen?: (id: string) => void;
    onmenu?: (id: string, itemId: string) => void;
    /** While files are dragged over the list: `target` lights the row up, `dim` fades it. */
    drop?: "target" | "dim";
    /** Shown at the row's right while it is the target: "Release to import here" and its data folder. */
    dropLabel?: { title: string; detail: string };
}

export class InstanceRowRules {
    /** The items without the default choice that does not fit: the default instance can only be cleared. */
    static menu(instance: Instance, items: MenuItem[]): MenuItem[] {
        const hidden = instance.isDefault ? "set-default" : "clear-default";
        return items.filter((item) => item.id !== hidden);
    }

    /** "Shared data · last played 2 h ago". */
    static activityLine(instance: Instance, text: InstanceRowText): string {
        return Template.fill(text.activityLine, {
            data: instance.dataMode === "shared" ? text.dataShared : text.dataOwn,
            activity: instance.activity,
        });
    }

    /** The update pill text, or `null` when the instance is up to date. */
    static updateLabel(instance: Instance, text: InstanceRowText): string | null {
        return instance.updateCount > 0 ? Template.plural(text.updates, instance.updateCount) : null;
    }
}
