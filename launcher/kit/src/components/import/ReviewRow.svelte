<script lang="ts">
    import { Template } from "../../text/Template";
    import { ReviewRowRules, type ReviewRowProps } from "./ReviewRow";

    let { item, text }: ReviewRowProps = $props();

    const kind = $derived(item.world ? "world" : (item.kind ?? "resource"));
    const warning = $derived(ReviewRowRules.warning(item, text));
</script>

<div class="amml-review-row">
    <span class="amml-review-row__kind amml-review-row__kind--{kind}">{text.kinds[kind]}</span>
    <span class="amml-review-row__name">
        {item.name}
        {#if item.world}
            <span class="amml-review-row__version">{Template.fill(text.worldDetail, { size: item.size ?? "", mode: item.mode ?? "" })}</span>
        {:else if item.version}
            <span class="amml-review-row__version">{item.version}</span>
        {/if}
    </span>
    <span class="amml-review-row__status amml-review-row__status--{ReviewRowRules.tone(item)}">
        {ReviewRowRules.status(item, text)}{item.nameTaken ? ` · ${text.beside}` : ""}
    </span>
</div>
{#if warning !== undefined}
    <div class="amml-review-row__warning">
        <span class="amml-review-row__warning-label">{ReviewRowRules.label(item, text)}</span>
        <span class="amml-review-row__warning-body">{warning}</span>
    </div>
{/if}

<style>
    .amml-review-row {
        display: flex;
        align-items: center;
        gap: 12px;
        padding: 10px 12px;
        border-radius: var(--radius-rad-md);
        background: var(--color-rad-void);
    }

    .amml-review-row__kind,
    .amml-review-row__warning-label {
        flex-shrink: 0;
        width: 82px;
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-label);
        letter-spacing: var(--tracking-rad-tag);
        line-height: 16px;
        text-transform: uppercase;
    }

    .amml-review-row__kind--resource {
        color: var(--color-rad-brand-lift);
    }

    .amml-review-row__kind--behavior {
        color: var(--color-spectrum-05);
    }

    .amml-review-row__kind--world {
        color: var(--color-rad-tx);
    }

    .amml-review-row__name {
        flex: 1 1 0;
        min-width: 0;
        color: var(--color-rad-tx);
        font-size: var(--text-rad-body-sm);
        line-height: 18px;
    }

    .amml-review-row__version {
        color: var(--color-rad-faint);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-mono);
    }

    .amml-review-row__status {
        flex-shrink: 0;
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-mono);
        line-height: 16px;
    }

    .amml-review-row__status--ok {
        color: var(--color-rad-ok);
    }

    .amml-review-row__status--warn {
        color: var(--color-rad-warn);
    }

    .amml-review-row__status--faint {
        color: var(--color-rad-faint);
    }

    .amml-review-row__warning {
        display: flex;
        align-items: flex-start;
        gap: 10px;
        padding: 10px 12px;
        border-radius: var(--radius-rad-md);
        background: var(--color-rad-warn-tint);
    }

    .amml-review-row__warning-label {
        color: var(--color-rad-warn);
        line-height: 18px;
    }

    .amml-review-row__warning-body {
        flex: 1 1 0;
        color: var(--color-rad-dim);
        font-size: var(--text-rad-small);
        line-height: 18px;
    }
</style>
