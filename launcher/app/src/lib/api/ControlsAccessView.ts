// What the backend says about Stream Deck access. The pairing text holds the secret: pass it to the clipboard, never draw it.
export interface ControlsAccessView {
    enabled: boolean;
    url: string;
    pairing: string | null;
}
