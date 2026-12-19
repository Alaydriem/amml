import { Template } from "../../text/Template";

/** What a dragged file is, from its extension. */
export type DropFileKind = "world" | "pack" | "addon";

export interface DropFile {
    name: string;
    kind: DropFileKind;
}

export interface DropZoneText {
    title: string;
    /** The line under the title: the file types, and for the Instances list that the folder is chosen next. */
    hint: string;
    /** Eyebrow over the target, with a `{count}` slot: "Release to import · {count} files". */
    release?: string;
    /** The same for one file. */
    releaseOne?: string;
    /** Template with a `{target}` slot: "Into {target}". */
    into?: string;
    kinds?: Record<DropFileKind, string>;
    /** The tab each kind lands on. */
    tabs?: Record<DropFileKind, string>;
    /** "Nothing is written yet. You see what is inside first." */
    nothingYet?: string;
}

export interface DropZoneProps {
    /** Drawn only while files are dragged over the page. */
    active: boolean;
    text: DropZoneText;
    /** The instance the files go to; with `files`, the overlay says what will happen. */
    target?: string;
    /** The dragged files that can be imported. None: the overlay shows the accepted types. */
    files?: DropFile[];
    /** Where they go, with the bold part marked by `**…**`: "They go into **shared data**, so … get them too." */
    scope?: string;
}

export class DropZoneRules {
    static kind(path: string): DropFileKind | null {
        const lower = path.toLowerCase();
        if (lower.endsWith(".mcworld")) return "world";
        if (lower.endsWith(".mcpack")) return "pack";
        if (lower.endsWith(".mcaddon")) return "addon";
        return null;
    }

    static release(text: DropZoneText, count: number): string {
        if (count === 1 && text.releaseOne !== undefined) return text.releaseOne;
        return Template.fill(text.release ?? text.title, { count });
    }

    /** True when the overlay can say what will happen. */
    static detailed(props: Pick<DropZoneProps, "target" | "files">): boolean {
        return props.target !== undefined && (props.files?.length ?? 0) > 0;
    }
}
