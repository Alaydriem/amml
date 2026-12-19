import type { DataTargetView } from "#lib/bindings/DataTargetView.ts";
import type { ImportReviewView } from "#lib/bindings/ImportReviewView.ts";
import type { PackView } from "#lib/bindings/PackView.ts";
import type { ReviewItemView } from "#lib/bindings/ReviewItemView.ts";
import type { WorldView } from "#lib/bindings/WorldView.ts";
import type { DropFile, ImportItem, ImportItemStatus, ImportReview, ImportTarget, Pack, World } from "@amml/launcher-kit";
import { DropZoneRules, Units } from "@amml/launcher-kit";

// Turns the bridge's world, pack and import review views into the kit's models. Sizes and dates are formatted here.
export class ImportPresenter {
    // the tab that shows the last item an import writes
    static lastTab(review: ImportReviewView): "worlds" | "packs" | null {
        let last: "worlds" | "packs" | null = null;
        for (const file of review.files) {
            if (file.refused !== null) continue;
            for (const item of file.items) {
                if (item.world) last = "worlds";
                else if (item.status === "new" || item.status === "replaces") last = "packs";
            }
        }
        return last;
    }

    static world(view: WorldView, units: Units = Units.en): World {
        return {
            id: view.id,
            name: view.name,
            ...(view.mode !== null ? { mode: view.mode } : {}),
            size: units.size(view.bytes),
            ...(view.lastPlayed !== null ? { lastPlayed: new Date(view.lastPlayed).toLocaleDateString() } : {}),
            readable: view.readable,
            packs: view.packs.map((pack) => ({
                kind: pack.kind,
                name: pack.name ?? pack.uuid,
                version: pack.version,
                where: pack.place ?? "missing",
            })),
        };
    }

    static pack(view: PackView): Pack {
        return {
            id: view.folder,
            name: view.name ?? view.folderName,
            ...(view.kind !== null ? { kind: view.kind } : {}),
            ...(view.version !== null ? { version: view.version } : {}),
            where: view.place,
            ...(view.world !== null ? { worldName: view.world } : {}),
            usedBy: view.usedBy,
            readable: view.name !== null,
        };
    }

    // `sharedLabel` names the shared folder ("Shared data"); an own folder is named by its instance
    static review(view: ImportReviewView, sharedLabel: string, units: Units = Units.en): ImportReview {
        return {
            target: ImportPresenter.targetLabel(view.target, sharedLabel),
            shared: view.target.shared,
            folder: view.target.folder,
            others: view.target.instances,
            ...(view.running !== null ? { running: view.running } : {}),
            files: view.files.map((file) => ({
                name: file.name,
                items: file.items.map((item) => ImportPresenter.item(item, units)),
                ...(file.refused !== null ? { refused: file.refused } : {}),
            })),
            packs: view.packs,
            worlds: view.worlds,
        };
    }

    static target(view: DataTargetView, sharedLabel: string): ImportTarget {
        return {
            id: view.id,
            label: ImportPresenter.targetLabel(view, sharedLabel),
            shared: view.shared,
            folder: view.folder,
            instances: view.instances,
            running: view.running,
        };
    }

    // the dragged files that can be imported, with their kind from the extension
    static dropFiles(paths: readonly string[]): DropFile[] {
        return paths.flatMap((path) => {
            const kind = DropZoneRules.kind(path);
            return kind === null ? [] : [{ name: ImportPresenter.fileName(path), kind }];
        });
    }

    static fileName(path: string): string {
        return path.split(/[\\/]/).pop() ?? path;
    }

    static targetLabel(target: DataTargetView, sharedLabel: string): string {
        return target.shared ? sharedLabel : target.instances.join(", ");
    }

    private static item(view: ReviewItemView, units: Units): ImportItem {
        return {
            world: view.world,
            name: view.name,
            ...(view.version !== null ? { version: view.version } : {}),
            ...(view.packKind !== null ? { kind: view.packKind } : {}),
            status: ImportPresenter.status(view),
            ...(view.oldVersion !== null ? { oldVersion: view.oldVersion } : {}),
            worlds: view.worlds,
            ...(view.world ? { size: units.size(view.bytes) } : {}),
            ...(view.mode !== null ? { mode: view.mode } : {}),
            nameTaken: view.nameTaken,
        };
    }

    private static status(view: ReviewItemView): ImportItemStatus {
        switch (view.status) {
            case "replaces":
                return "replaces";
            case "alreadyThere":
                return "already-there";
            case "alreadyThereDevelopment":
                return "already-there-development";
            case "staysInWorld":
                return "stays-in-world";
            case "newWorld":
                return "new-world";
            default:
                return "new";
        }
    }
}
