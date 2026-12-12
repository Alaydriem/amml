import type { ConfirmDialogText } from "../components/dialogs";

export interface AgentsSettingsScreenText {
    heading: string;
    allowLabel: string;
    /** Label of the row that shows the hub address while access is on. */
    hubAddress: string;
    /** Shown under the switch while access is off. */
    offNote: string;
    copyCommand: string;
    copyJson: string;
    rotate: string;
    /** Asked before the secret is rotated; `body` says what stops working. */
    rotateConfirm: ConfirmDialogText;
}

export interface AgentsSettingsScreenProps {
    /** Whether agents may reach the hub. */
    enabled: boolean;
    /** Where agents reach the hub. Drawn while the switch is on. */
    hubUrl?: string;
    /** The pairing line for a command-line agent. Never drawn: it only goes to `oncopycommand`. */
    pairingCommand?: string;
    /** The pairing text as JSON. Never drawn: it only goes to `oncopyjson`. */
    pairingJson?: string;
    text: AgentsSettingsScreenText;
    onenabledchange?: (on: boolean) => void;
    oncopycommand?: (command: string) => void;
    oncopyjson?: (json: string) => void;
    /** Called after the player confirms the rotation. */
    onrotate?: () => void;
}
