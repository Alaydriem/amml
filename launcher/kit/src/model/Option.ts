/** One choice of a select, a segmented control or a list of sections. */
export interface Option {
    id: string;
    label: string;
    /** Shown but not pickable. */
    disabled?: boolean;
}
