import type { ImportFile, ImportReview } from "../../model";
import { Template } from "../../text/Template";
import type { ReviewRowText } from "./ReviewRow";

export interface ImportReviewDialogText {
    /** Template with a `{target}` slot: "Import into {target}". */
    eyebrow: string;
    /** Added to the eyebrow: " · shared data" and " · own data". */
    sharedTag: string;
    ownTag: string;
    /** Title for several files, with a `{count}` slot: "{count} files". One file shows its name. */
    filesTitle: string;
    /** Section head of one file, with a `{summary}` slot: "In this file · {summary}". */
    inThisFile: string;
    counts: { pack: string; packs: string; world: string; worlds: string };
    /** Template with a `{what}` slot: "Import {what}". */
    importLabel: string;
    /** The primary button for one world and no pack: "Import world". */
    importWorld: string;
    and: string;
    /** Shown after a refused file's name. */
    skipped: string;
    /** Template with `{folder}` and `{others}` slots; `**…**` marks emphasis. */
    shared: string;
    /** The shared callout when no other instance uses the folder. Template with a `{folder}` slot. */
    sharedAlone: string;
    own: string;
    /** Template with a `{name}` slot. */
    running: string;
    cancel: string;
    close: string;
    back: string;
    row: ReviewRowText;
}

export interface ImportReviewDialogProps {
    open?: boolean;
    inline?: boolean;
    review: ImportReview;
    text: ImportReviewDialogText;
    /** Shows the Back button (the review came from "Choose where"). */
    back?: boolean;
    onconfirm?: () => void;
    oncancel?: () => void;
    onback?: () => void;
}

export class ImportReviewDialogRules {
    static count(n: number, one: string, many: string): string {
        return n === 1 ? one : Template.fill(many, { count: n });
    }

    static what(packs: number, worlds: number, text: ImportReviewDialogText): string {
        const parts: string[] = [];
        if (packs > 0) parts.push(ImportReviewDialogRules.count(packs, text.counts.pack, text.counts.packs));
        if (worlds > 0) parts.push(ImportReviewDialogRules.count(worlds, text.counts.world, text.counts.worlds));
        return parts.join(` ${text.and} `);
    }

    /** What one file holds: "2 packs", "1 world and 1 pack inside it" is the app's concern; this counts rows. */
    static fileSummary(file: ImportFile, text: ImportReviewDialogText): string {
        const worlds = file.items.filter((item) => item.world).length;
        const packs = file.items.length - worlds;
        return ImportReviewDialogRules.what(packs, worlds, text);
    }

    static primary(review: ImportReview, text: ImportReviewDialogText): string {
        if (review.packs === 0 && review.worlds === 1) return text.importWorld;
        return Template.fill(text.importLabel, { what: ImportReviewDialogRules.what(review.packs, review.worlds, text) });
    }

    /** Nothing to write, or a game on the target runs. */
    static disabled(review: ImportReview): boolean {
        return review.packs + review.worlds === 0 || review.running !== undefined;
    }

    /** Every file is refused: the dialog only explains, and its one button closes it. */
    static closeOnly(review: ImportReview): boolean {
        return review.files.length > 0 && review.files.every((file) => file.refused !== undefined);
    }

    static title(review: ImportReview, text: ImportReviewDialogText): string {
        const only = review.files.length === 1 ? review.files[0] : undefined;
        return only !== undefined ? only.name : Template.fill(text.filesTitle, { count: review.files.length });
    }

    static eyebrow(review: ImportReview, text: ImportReviewDialogText): string {
        return Template.fill(text.eyebrow, { target: review.target }) + (review.shared ? text.sharedTag : text.ownTag);
    }

    /** `note` is the quiet line that says where the files go; `fault` is the running game that locks the dialog. */
    static callout(review: ImportReview, text: ImportReviewDialogText): { tone: "note" | "fault"; body: string } {
        if (review.running !== undefined) return { tone: "fault", body: Template.fill(text.running, { name: review.running }) };
        if (!review.shared) return { tone: "note", body: text.own };
        if (review.others.length === 0) return { tone: "note", body: Template.fill(text.sharedAlone, { folder: review.folder }) };
        return {
            tone: "note",
            body: Template.fill(text.shared, { folder: review.folder, others: review.others.join(", ") }),
        };
    }
}
