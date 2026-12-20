export interface ExportNoticeText {
    /** Template with `{file}` and `{folder}` slots, the bold part marked by `**…**`: "Exported **{file}** to {folder}". */
    body: string;
    showInFolder: string;
}

export interface ExportNoticeProps {
    text: ExportNoticeText;
    file: string;
    folder: string;
    onshow?: () => void;
}
