import type { CardView } from "#lib/bindings/CardView.ts";
import type { NewInstanceModView } from "#lib/bindings/NewInstanceModView.ts";
import type { CatalogLayoutView } from "#lib/bindings/CatalogLayoutView.ts";
import type { ModDetailView } from "#lib/bindings/ModDetailView.ts";
import type { ModCard, ModDetail, ResultGroup } from "@amml/launcher-kit";
import { ModNoteTextSet, type ModNoteText } from "#lib/text/ModNoteTextSet.ts";
import { NeedsAmmlNote } from "./NeedsAmmlNote.ts";
import { SwatchRules } from "./SwatchRules.ts";

// Turns catalogue facts into the kit's card, detail and group models.
export class CatalogPresenter {
    static toCard(view: CardView, notes: ModNoteText = ModNoteTextSet.build()): ModCard {
        const needs = view.needsAmml;
        return {
            id: view.id,
            registryId: view.registryId,
            title: view.title,
            summary: view.summary,
            tags: view.tags,
            version: view.version,
            size: view.size,
            icon: view.iconUrl ?? undefined,
            swatch: SwatchRules.forName(view.id),
            state: view.state,
            blockedNote: view.state === "needsAmml" && needs ? NeedsAmmlNote.blocked(needs, notes) : undefined,
            laterNote:
                (view.state === "installed" || view.state === "available" || view.state === "update") && needs
                    ? NeedsAmmlNote.later(needs, notes)
                    : undefined,
        };
    }

    // A row of the mod step of a new instance: a core mod is locked on, a mod that needs a newer AMML is blocked, and an
    // optional mod starts unticked.
    static toNewInstanceCard(view: NewInstanceModView, coreNote: string, notes: ModNoteText = ModNoteTextSet.build()): ModCard {
        const needs = view.needsAmml;
        return {
            id: view.id,
            registryId: "",
            title: view.title,
            summary: view.summary,
            tags: [],
            version: view.version,
            size: view.size,
            icon: view.iconUrl ?? undefined,
            swatch: SwatchRules.forName(view.id),
            state: needs ? "needsAmml" : "available",
            blockedNote: needs ? NeedsAmmlNote.blocked(needs, notes) : undefined,
            lockedNote: view.core ? coreNote : undefined,
            optional: view.optional,
        };
    }

    static toDetail(view: ModDetailView, registryName: string, notes: ModNoteText = ModNoteTextSet.build()): ModDetail {
        return {
            ...CatalogPresenter.toCard(view.card, notes),
            registryName,
            description: view.description ?? undefined,
            authors: view.authors,
            license: view.license,
            sourceLabel: view.source.replace(/^https?:\/\/(www\.)?github\.com\//, ""),
            sourceUrl: view.source,
            api: view.api,
            hasChecksum: view.sha256 !== "",
        };
    }

    // The groups of a browse list. `loaded` holds the cards of each page that has come, by page number (from 1).
    // A group's rows start at the first loaded page it touches and run on while the next pages are loaded too.
    static toGroups(layout: CatalogLayoutView, loaded: ReadonlyMap<number, readonly ModCard[]>): ResultGroup[] {
        return layout.groups.map((group) => {
            const first = Math.floor(group.start / layout.pageSize) + 1;
            const last = Math.floor((group.start + group.total - 1) / layout.pageSize) + 1;
            let from = first;
            while (from <= last && !loaded.has(from)) from += 1;
            const base = (from - 1) * layout.pageSize;
            const run: ModCard[] = [];
            for (let page = from; page <= last && loaded.has(page); page += 1) run.push(...(loaded.get(page) ?? []));
            const low = Math.max(group.start, base);
            const high = Math.min(group.start + group.total, base + run.length);
            return {
                id: group.id,
                label: group.label,
                registryId: layout.registryId,
                rows: from > last ? [] : run.slice(low - base, Math.max(low - base, high - base)),
                offset: from > last ? group.start : low,
                start: group.start,
                total: group.total,
                pageSize: layout.pageSize,
            };
        });
    }
}
