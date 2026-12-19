export interface CopySettingsPanelText {
    heading: string;
    /** What the panel does, under the heading. */
    note: string;
    /** The button that opens the wizard. */
    open: string;
}

export interface CopySettingsPanelProps {
    text: CopySettingsPanelText;
    onopen?: () => void;
}
