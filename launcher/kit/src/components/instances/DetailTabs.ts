/** One tab of the instance page. */
export interface DetailTab {
    id: string;
    label: string;
    count: number;
}

export interface DetailTabsProps {
    tabs: DetailTab[];
    /** Id of the selected tab. The parent answers `onchange` with a new value. */
    value: string;
    /** Accessible name of the tab list. */
    label: string;
    onchange?: (id: string) => void;
}
