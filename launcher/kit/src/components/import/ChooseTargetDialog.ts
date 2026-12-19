import type { ImportTarget } from "../../model";

export interface ChooseTargetDialogText {
    /** Template with a `{count}` slot: "Opened from Explorer · {count} files". */
    eyebrow: string;
    title: string;
    folderLabel: string;
    ownTag: string;
    /** Added after a running instance's name: "(running)". */
    running: string;
    /** `**…**` marks emphasis. */
    note: string;
    cancel: string;
    next: string;
}

export interface ChooseTargetDialogProps {
    open?: boolean;
    inline?: boolean;
    /** File names, shown under the title. */
    files: string[];
    targets: ImportTarget[];
    /** The picked target; null until the player picks one. */
    value: string | null;
    text: ChooseTargetDialogText;
    onchange?: (id: string) => void;
    onnext?: () => void;
    oncancel?: () => void;
}
