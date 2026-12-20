<script lang="ts">
    import Icon from "../primitives/Icon.svelte";
    import type { DropHintProps } from "./DropHint";

    let { text }: DropHintProps = $props();
</script>

<p class="amml-drop-hint">
    <span class="amml-drop-hint__icon"><Icon name="download" size={16} /></span>
    <span>{text}</span>
</p>

<style>
    .amml-drop-hint {
        display: flex;
        align-items: center;
        gap: 12px;
        margin: 18px 0 16px;
        padding: 14px 16px;
        border: 1px dashed var(--color-rad-line-2);
        border-radius: var(--radius-rad-md);
        color: var(--color-rad-faint);
        font-size: var(--text-rad-body-sm);
        line-height: 20px;
    }

    .amml-drop-hint__icon {
        display: flex;
        flex-shrink: 0;
    }
</style>
