export interface WhereLineText {
    /** The bold words: "Shared data." or "Own data." */
    label: string;
    /** One plain sentence after them. */
    body: string;
}

export interface WhereLineProps {
    text: WhereLineText;
    /** The data folder, shown at the right. */
    folder: string;
}
