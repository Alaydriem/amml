<script lang="ts">
    import { Callout, ChooseTargetDialog, FaultBanner, ImportReviewDialog } from "@amml/launcher-kit";
    import { FaultPresenter } from "#lib/present/FaultPresenter.ts";
    import { ImportPresenter } from "#lib/present/ImportPresenter.ts";
    import type { ImportStore } from "#lib/stores/ImportStore.svelte.ts";
    import { ImportTextSet } from "#lib/text/ImportTextSet.ts";

    let { importer }: { importer: ImportStore } = $props();

    const reviewText = $derived(ImportTextSet.review());
    const review = $derived(importer.review ? ImportPresenter.review(importer.review, ImportTextSet.sharedLabel()) : null);
    const targets = $derived(importer.targets.map((target) => ImportPresenter.target(target, ImportTextSet.sharedLabel())));
</script>

{#if importer.step === "choose"}
    <ChooseTargetDialog
        open
        files={importer.files.map((file) => ImportPresenter.fileName(file))}
        {targets}
        value={importer.target}
        text={ImportTextSet.chooseTarget(importer.origin)}
        onchange={(id) => importer.choose(id)}
        onnext={() => importer.next()}
        oncancel={() => importer.cancel()}
    />
{/if}
{#if importer.step === "review" && review}
    <ImportReviewDialog
        open
        {review}
        text={reviewText}
        back={importer.fromChoose}
        onconfirm={() => importer.confirm()}
        oncancel={() => importer.cancel()}
        onback={() => importer.back()}
    />
{/if}
{#if importer.fault}
    {@const shown = FaultPresenter.present(importer.fault)}
    <div class="import-fault" role="alert">
        <FaultBanner fault={shown.fault} text={shown.text} onaction={() => importer.cancel()} />
    </div>
{/if}
{#if importer.notice}
    <div class="import-notice" role="status"><Callout tone="ok">{importer.notice}</Callout></div>
{/if}

<style>
    .import-fault {
        position: fixed;
        top: 86px;
        right: 40px;
        left: 40px;
        z-index: 120;
    }

    .import-notice {
        position: fixed;
        right: 40px;
        bottom: 84px;
        z-index: 50;
    }
</style>
