<script module lang="ts">
    import type { GalleryMeta } from "../Gallery";
    export const meta: GalleryMeta = { title: "06j Import review", group: "Screens", order: 6.1, frame: false };
</script>

<script lang="ts">
    import { ChooseTargetDialog, DropZone, ImportReviewDialog } from "../../src/components/import";
    import { ImportFixtures } from "../../src/fixtures/importReview";
    import { chooseTargetEn, dropZoneEn, importReviewEn } from "../../src/text/en/importReview";

    // `?sheet=06n` shows one state alone, for a screenshot
    const only = new URLSearchParams(location.search).get("sheet");
    const sheets = [
        { id: "06j", label: "06j Review an add-on (shared)", review: ImportFixtures.addon, back: false },
        { id: "06k", label: "06k Review a world (own data)", review: ImportFixtures.ownWorld, back: false },
        { id: "06n", label: "06n Several files (from Choose where)", review: ImportFixtures.several, back: true },
        { id: "06o", label: "06o Refused, game running", review: ImportFixtures.running, back: false },
        { id: "06p", label: "06p Not a valid file", review: ImportFixtures.invalid, back: false },
    ];
    const shown = $derived(only === null ? sheets : sheets.filter((sheet) => sheet.id === only));
</script>

<div class="sheets">
    {#each shown as sheet (sheet.id)}
        <section class="sheet">
            <p class="sheet__label">{sheet.label}</p>
            <ImportReviewDialog inline review={sheet.review} text={importReviewEn} back={sheet.back} />
        </section>
    {/each}
    {#if only === null || only === "06m"}
        <section class="sheet">
            <p class="sheet__label">06m Choose where</p>
            <ChooseTargetDialog
                inline
                files={["better-tools-2.4.mcaddon", "skyblock-classic.mcworld"]}
                targets={ImportFixtures.targets}
                value={null}
                text={chooseTargetEn}
            />
        </section>
    {/if}
    {#if only === null || only === "06l"}
        <section class="sheet">
            <p class="sheet__label">06l Drop a file</p>
            <div class="drop-host"><DropZone active text={dropZoneEn} /></div>
        </section>
    {/if}
</div>

<style>
    .sheets {
        display: flex;
        flex-wrap: wrap;
        gap: 32px;
        padding: 24px;
    }

    .sheet {
        display: flex;
        flex-direction: column;
        gap: 10px;
    }

    .sheet__label {
        margin: 0;
        color: var(--color-rad-faint);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-label);
    }

    .drop-host {
        position: relative;
        width: 760px;
        height: 360px;
        background: var(--color-rad-void-2);
        border-radius: var(--radius-rad-lg);
    }
</style>
