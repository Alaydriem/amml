import type { Instance } from "../../model";
import type { MenuItem } from "../primitives/Menu";
import type { InstanceRowText } from "./InstanceRow";

export interface InstanceListProps {
    instances: Instance[];
    text: InstanceRowText;
    /** Items of every row menu. */
    menuItems: MenuItem[];
    /** Accessible name of the list. */
    label: string;
    onlaunch?: (id: string) => void;
    onopen?: (id: string) => void;
    onmenu?: (id: string, itemId: string) => void;
    /** Files are dragged over the list. */
    dropping?: boolean;
    /** The rows a drop goes to (all instances on one data folder) and the label the first of them shows. */
    dropTarget?: DropTarget | null;
}

export interface DropTarget {
    ids: string[];
    title: string;
    detail: string;
}

export class InstanceListRules {
    /** The drop state of one row while files are dragged; `undefined` when nothing is dragged. */
    static drop(id: string, dropping: boolean, target: DropTarget | null | undefined): "target" | "dim" | undefined {
        if (!dropping) return undefined;
        return target?.ids.includes(id) ? "target" : "dim";
    }

    /** True for the first row of a target run and false for the others; the run's rows meet without a gap. */
    static edges(ids: string[], index: number, target: DropTarget | null | undefined): { top: boolean; bottom: boolean } {
        const on = (at: number) => at >= 0 && at < ids.length && (target?.ids.includes(ids[at] ?? "") ?? false);
        return { top: !on(index - 1), bottom: !on(index + 1) };
    }
}
