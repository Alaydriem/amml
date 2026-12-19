import type { Pack } from "../../model";
import type { PackRowText } from "./PackRow";
import type { MenuItem } from "../primitives/Menu";

export interface PackTableText {
    columns: { pack: string; kind: string; version: string; where: string };
    tableLabel: string;
    row: PackRowText;
}

export interface PackTableProps {
    packs: Pack[];
    text: PackTableText;
    menuItems?: MenuItem[];
    onmenu?: (id: string, itemId: string) => void;
}
