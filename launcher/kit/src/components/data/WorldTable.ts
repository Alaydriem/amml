import type { World } from "../../model";
import type { WorldRowText } from "./WorldRow";
import type { MenuItem } from "../primitives/Menu";

export interface WorldTableText {
    columns: { world: string; resourcePacks: string; behaviorPacks: string; lastPlayed: string };
    /** Accessible name of the table. */
    tableLabel: string;
    row: WorldRowText;
}

export interface WorldTableProps {
    worlds: World[];
    text: WorldTableText;
    /** Every row's menu; none draws no menus. */
    menuItems?: MenuItem[];
    onmenu?: (id: string, itemId: string) => void;
}
