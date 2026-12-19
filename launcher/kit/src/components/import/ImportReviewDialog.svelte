<script lang="ts">
    import { Template } from "../../text/Template";
    import Button from "../primitives/Button.svelte";
    import Callout from "../primitives/Callout.svelte";
    import Dialog from "../primitives/Dialog.svelte";
    import Eyebrow from "../primitives/Eyebrow.svelte";
    import Icon from "../primitives/Icon.svelte";
    import RichText from "../primitives/RichText.svelte";
    import { ImportReviewDialogRules, type ImportReviewDialogProps } from "./ImportReviewDialog";
    import ReviewRow from "./ReviewRow.svelte";

    let { open = false, inline = false, review, text, back = false, onconfirm, oncancel, onback }: ImportReviewDialogProps = $props();

    const several = $derived(review.files.length > 1);
    const callout = $derived(ImportReviewDialogRules.callout(review, text));
    const closeOnly = $derived(ImportReviewDialogRules.closeOnly(review));
</script>

<Dialog
    {open}
    {inline}
    size="xl"
    eyebrow={ImportReviewDialogRules.eyebrow(review, text)}
    eyebrowTone="faint"
    title={ImportReviewDialogRules.title(review, text)}
    onclose={() => oncancel?.()}
>
    {#each review.files as file, fileIndex (fileIndex)}
        <section class="amml-import-review__file">
            {#if several}
                <span class="amml-import-review__file-name">
                    {file.name}{#if file.refused !== undefined}{" "}<span class="amml-import-review__skipped">· {text.skipped}</span>{/if}
                </span>
            {:else if file.refused === undefined}
                <Eyebrow size="sm">{Template.fill(text.inThisFile, { summary: ImportReviewDialogRules.fileSummary(file, text) })}</Eyebrow>
            {/if}
            {#if file.refused !== undefined}
                {#if several}
                    <div class="amml-import-review__refused">{file.refused}</div>
                {:else}
                    <Callout tone="fault">{file.refused}</Callout>
                {/if}
            {:else}
                {#each file.items as item, index (index)}
                    <ReviewRow {item} text={text.row} />
                {/each}
            {/if}
        </section>
    {/each}
    {#if !closeOnly}
        {#if callout.tone === "fault"}
            <Callout tone="fault">
                <RichText parts={Template.parts(callout.body, {})} />
            </Callout>
        {:else}
            <p class="amml-import-review__note">
                <span class="amml-import-review__note-icon"><Icon name="layers" size={16} /></span>
                <span><RichText parts={Template.parts(callout.body, {})} /></span>
            </p>
        {/if}
    {/if}
    {#snippet actions()}
        <div class="amml-import-review__actions" class:amml-import-review__actions--back={back}>
            {#if back}
                <Button variant="ghost" onclick={() => onback?.()}>{#snippet children()}{text.back}{/snippet}</Button>
            {/if}
            <div class="amml-import-review__end">
                {#if closeOnly}
                    <Button variant="secondary" onclick={() => oncancel?.()}>{#snippet children()}{text.close}{/snippet}</Button>
                {:else}
                    {#if !back}
                        <Button variant="ghost" onclick={() => oncancel?.()}>{#snippet children()}{text.cancel}{/snippet}</Button>
                    {/if}
                    <Button variant="primary" disabled={ImportReviewDialogRules.disabled(review)} onclick={() => onconfirm?.()}>
                        {#snippet children()}{ImportReviewDialogRules.primary(review, text)}{/snippet}
                    </Button>
                {/if}
            </div>
        </div>
    {/snippet}
</Dialog>

<style>
    .amml-import-review__note {
        display: flex;
        align-items: flex-start;
        gap: 10px;
        margin: 0;
        color: var(--color-rad-dim);
        font-size: var(--text-rad-small);
        line-height: 20px;
    }

    .amml-import-review__note-icon {
        display: flex;
        flex-shrink: 0;
        margin-top: 2px;
        color: var(--color-rad-brand-lift);
    }

    .amml-import-review__file {
        display: flex;
        flex-direction: column;
        gap: 6px;
    }

    .amml-import-review__file-name {
        color: var(--color-rad-dim);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-mono);
        line-height: 16px;
    }

    .amml-import-review__skipped {
        color: var(--color-rad-fault);
    }

    .amml-import-review__refused {
        padding: 10px 12px;
        border-radius: var(--radius-rad-md);
        background: var(--color-rad-fault-wash);
        color: var(--color-rad-dim);
        font-size: var(--text-rad-small);
        line-height: 18px;
    }

    .amml-import-review__actions {
        display: flex;
        flex: 1 1 0;
        justify-content: flex-end;
    }

    .amml-import-review__actions--back {
        justify-content: space-between;
    }

    .amml-import-review__end {
        display: flex;
        gap: 9px;
    }
</style>
