import type { ChoiceItem, SettingsCopyPreview } from "../model";
import { Template } from "../text/Template";

export interface CopySettingsWizardText {
    title: string;
    /** Template with `{current}` and `{total}` slots. */
    step: string;
    fromLabel: string;
    toLabel: string;
    /** Template with a `{name}` slot: the source is not in the target list. */
    sourceLeftOut: string;
    /** Template with `{from}` and `{to}` slots. */
    fromTo: string;
    /** Template with a `{to}` slot: the mods whose settings in the target are replaced. */
    replaced: string;
    notCopied: string;
    /** Each reason; `{to}` names the target. */
    reasons: { notInTarget: string; notInNewInstanceList: string; failedToInstall: string };
    /** Shown on the review step when no mod has settings to copy. */
    nothing: string;
    loading: string;
    back: string;
    cancel: string;
    next: string;
    copy: string;
}

export type CopySettingsStep = 1 | 2 | 3;

export interface CopySettingsWizardProps {
    open: boolean;
    step: CopySettingsStep;
    /** Every instance as a card; the app marks a running one `disabled`. */
    instances: ChoiceItem[];
    from: string | null;
    to: string | null;
    /** The review of step 3; absent while it loads. */
    preview?: SettingsCopyPreview;
    text: CopySettingsWizardText;
    /** Draws the dialog in the flow with no scrim (gallery sheets). */
    inline?: boolean;
    onfromchange?: (id: string) => void;
    ontochange?: (id: string) => void;
    onnext?: () => void;
    onback?: () => void;
    oncancel?: () => void;
    oncopy?: () => void;
}

export class CopySettingsWizardRules {
    static readonly STEPS = 3;

    /** The instances a copy may go into: every one but the source. */
    static targets(instances: readonly ChoiceItem[], from: string | null): ChoiceItem[] {
        return instances.filter((instance) => instance.id !== from);
    }

    /** Next is allowed on step 1 with a source and on step 2 with a target. */
    static canNext(step: CopySettingsStep, from: string | null, to: string | null): boolean {
        if (step === 1) return from !== null;
        if (step === 2) return to !== null;
        return false;
    }

    /** Copy is allowed on the review step once the review shows a mod to copy. */
    static canCopy(step: CopySettingsStep, preview: SettingsCopyPreview | undefined): boolean {
        return step === 3 && preview !== undefined && preview.copied.length > 0;
    }

    static reason(text: CopySettingsWizardText, row: SettingsCopyPreview["notCopied"][number], to: string): string {
        const reason = Template.fill(text.reasons[row.reason], { to });
        return row.detail === undefined ? reason : `${reason} ${row.detail}`;
    }
}
