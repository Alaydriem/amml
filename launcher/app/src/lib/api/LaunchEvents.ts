import { listen } from "@tauri-apps/api/event";

// The launcher says how a launch from outside the window, the command line or a control, ended.
export class LaunchEvents {
    static readonly EVENT = "launcher://launch-fault";

    static readonly LAUNCHED_EVENT = "launcher://launched";

    static subscribe(receive: () => void): Promise<() => void> {
        return listen<null>(LaunchEvents.EVENT, () => receive());
    }

    static subscribeLaunched(receive: () => void): Promise<() => void> {
        return listen<null>(LaunchEvents.LAUNCHED_EVENT, () => receive());
    }
}
