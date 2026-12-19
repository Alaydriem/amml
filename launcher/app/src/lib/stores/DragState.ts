// The drag of files over a page, from Tauri's drag events. Tauri sends `over` on every mouse move: it keeps the drag;
// only `leave` and `drop` end it.
export type DragPayload =
    | { type: "enter"; paths: string[]; position: { x: number; y: number } }
    | { type: "over"; position: { x: number; y: number } }
    | { type: "drop"; paths: string[]; position: { x: number; y: number } }
    | { type: "leave" };

export class DragState {
    // files are over the page
    active = false;
    // the paths of the drag, known from `enter`
    paths: string[] = [];

    apply(payload: DragPayload): void {
        switch (payload.type) {
            case "enter":
                this.paths = payload.paths;
                this.active = payload.paths.length > 0;
                break;
            case "over":
                break;
            case "drop":
            case "leave":
                this.active = false;
                this.paths = [];
                break;
        }
    }
}
