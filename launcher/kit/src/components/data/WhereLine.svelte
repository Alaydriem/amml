<script lang="ts">
    import Icon from "../primitives/Icon.svelte";
    import type { WhereLineProps } from "./WhereLine";

    let { text, folder }: WhereLineProps = $props();
</script>

<p class="amml-where-line">
    <span class="amml-where-line__icon"><Icon name="layers" size={16} /></span>
    <span class="amml-where-line__text"><strong>{text.label}</strong> {text.body}</span>
    <span class="amml-where-line__folder" title={folder}>{folder}</span>
</p>

<style>
    .amml-where-line {
        display: flex;
        align-items: center;
        gap: 12px;
        margin: 0;
        padding: 0 4px 14px;
    }

    .amml-where-line__icon {
        display: flex;
        flex-shrink: 0;
        color: var(--color-rad-brand-lift);
    }

    .amml-where-line__text {
        flex: 1 1 0;
        min-width: 0;
        color: var(--color-rad-dim);
        font-size: var(--text-rad-body-sm);
        line-height: 20px;
    }

    .amml-where-line__text strong {
        color: var(--color-rad-tx);
        font-weight: var(--font-weight-rad-strong);
    }

    .amml-where-line__folder {
        flex-shrink: 1;
        overflow: hidden;
        max-width: 40%;
        color: var(--color-rad-faint);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-mono);
        letter-spacing: var(--tracking-rad-mono);
        line-height: 16px;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
</style>
