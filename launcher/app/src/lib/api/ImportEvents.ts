import { listen } from "@tauri-apps/api/event";

// The launcher says import files from Windows wait in its inbox.
export class ImportEvents {
    static readonly EVENT = "launcher://import-files";

    static subscribe(receive: () => void): Promise<() => void> {
        return listen<null>(ImportEvents.EVENT, () => receive());
    }
}
