/** A data folder an import can go to, as "Choose where" lists it. */
export interface ImportTarget {
    id: string;
    /** "Shared data" or the instance name of an own folder. */
    label: string;
    shared: boolean;
    folder: string;
    /** The instances that use the folder. */
    instances: string[];
    /** Those of them whose game runs now. */
    running: string[];
}
