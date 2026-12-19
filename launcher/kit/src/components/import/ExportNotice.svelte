<script lang="ts">
    import Button from "../primitives/Button.svelte";
    import RichText from "../primitives/RichText.svelte";
    import { Template } from "../../text/Template";
    import type { ExportNoticeProps } from "./ExportNotice";

    let { text, file, folder, onshow }: ExportNoticeProps = $props();
</script>

<div class="amml-export-notice" role="status">
    <span class="amml-export-notice__dot" aria-hidden="true"></span>
    <span class="amml-export-notice__text"><RichText parts={Template.parts(text.body, { file, folder })} /></span>
    <Button variant="ghost" size="sm" onclick={() => onshow?.()}>{#snippet children()}{text.showInFolder}{/snippet}</Button>
</div>

<style>
    .amml-export-notice {
        display: inline-flex;
        align-items: center;
        gap: 14px;
        padding: 8px 8px 8px 16px;
        border-radius: var(--radius-rad-md);
        background: var(--color-rad-sheet);
        box-shadow:
            inset 0 0 0 1px var(--color-rad-ok-edge),
            0 12px 32px var(--color-rad-shadow);
    }

    .amml-export-notice__dot {
        flex-shrink: 0;
        width: 8px;
        height: 8px;
        border-radius: var(--radius-rad-hair);
        background: var(--color-rad-ok);
    }

    .amml-export-notice__text {
        color: var(--color-rad-tx);
        font-size: var(--text-rad-body-sm);
        line-height: 20px;
    }
</style>
