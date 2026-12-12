// What the backend says about agent access. The pairing strings hold the secret: pass them to the clipboard, never draw them.
export interface AgentAccessView {
    enabled: boolean;
    hubUrl: string;
    pairingCommand: string | null;
    pairingJson: string | null;
}
