import { describe, expect, it } from "vitest";
import { DragState } from "#lib/stores/DragState.ts";

const at = { x: 10, y: 20 };

describe("DragState", () => {
    it("a drag stays active through every over event until leave", () => {
        const drag = new DragState();

        drag.apply({ type: "enter", paths: ["C:\\in\\a.mcpack"], position: at });
        drag.apply({ type: "over", position: at });
        drag.apply({ type: "over", position: { x: 30, y: 40 } });
        expect(drag.active).toBe(true);
        expect(drag.paths).toEqual(["C:\\in\\a.mcpack"]);

        drag.apply({ type: "leave" });
        expect(drag.active).toBe(false);
    });

    it("a drop ends the drag", () => {
        const drag = new DragState();
        drag.apply({ type: "enter", paths: ["C:\\in\\a.mcpack"], position: at });

        drag.apply({ type: "drop", paths: ["C:\\in\\a.mcpack"], position: at });

        expect(drag.active).toBe(false);
        expect(drag.paths).toEqual([]);
    });
});
