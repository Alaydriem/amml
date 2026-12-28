import type { ConfirmDialogText } from "../components/dialogs";
import type { Option } from "../model";

export interface StreamDeckSettingsScreenText {
    heading: string;
    allowLabel: string;
    /** Label of the row that shows the hub address while access is on. */
    hubAddress: string;
    /** Shown under the switch while access is off. */
    offNote: string;
    copyPairing: string;
    rotate: string;
    /** Asked before the secret is rotated; `body` says what stops working. */
    rotateConfirm: ConfirmDialogText;
    defaultHeading: string;
    /** Label of the row and accessible name of the list. */
    defaultLabel: string;
    defaultNote: string;
    /** The choice of no default instance. */
    none: string;
    /** The list entry of a saved default that is gone; `{name}` is its name. */
    missingOption: string;
    /** Shown when the saved default is gone; `{name}` is its name. */
    missingNote: string;
}

export interface StreamDeckSettingsScreenProps {
    /** Whether a Stream Deck may reach the hub. */
    enabled: boolean;
    /** Where the Stream Deck reaches the hub. Drawn while the switch is on. */
    url?: string;
    /** The pairing text of the plugin. Never drawn: it only goes to `oncopypairing`. */
    pairing?: string;
    /** The names of the instances; `null` until they are read, and then no list is drawn. */
    instances: string[] | null;
    defaultInstance: string | null;
    text: StreamDeckSettingsScreenText;
    onenabledchange?: (on: boolean) => void;
    oncopypairing?: (pairing: string) => void;
    /** Called after the player confirms the rotation. */
    onrotate?: () => void;
    /** Called with the picked instance, or `null` for none. */
    ondefaultchange?: (name: string | null) => void;
}

export class StreamDeckSettingsScreenRules {
    /** The saved default when no instance has its name. */
    static missing(instances: string[], saved: string | null): string | null {
        return saved === null || instances.includes(saved) ? null : saved;
    }

    /** None first, then a saved default that is gone, so that the list still shows it, then the instances. */
    static options(instances: string[], saved: string | null, text: StreamDeckSettingsScreenText): Option[] {
        const missing = StreamDeckSettingsScreenRules.missing(instances, saved);
        return [
            { id: "", label: text.none },
            ...(missing === null ? [] : [{ id: missing, label: text.missingOption.replace("{name}", () => missing) }]),
            ...instances.map((name) => ({ id: name, label: name })),
        ];
    }
}
