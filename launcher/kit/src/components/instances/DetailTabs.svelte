<script lang="ts">
    import type { DetailTabsProps } from "./DetailTabs";

    let { tabs, value, label, onchange }: DetailTabsProps = $props();

    function key(event: KeyboardEvent, index: number) {
        const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
        if (step === 0 || tabs.length === 0) return;
        event.preventDefault();
        const next = tabs[(index + step + tabs.length) % tabs.length];
        if (next !== undefined) onchange?.(next.id);
    }
</script>

<div class="amml-detail-tabs" role="tablist" aria-label={label}>
    {#each tabs as tab, index (tab.id)}
        <button
            type="button"
            role="tab"
            class="amml-detail-tabs__tab"
            class:amml-detail-tabs__tab--on={tab.id === value}
            aria-selected={tab.id === value}
            tabindex={tab.id === value ? 0 : -1}
            onclick={() => onchange?.(tab.id)}
            onkeydown={(event) => key(event, index)}
        >
            <span class="amml-detail-tabs__label">{tab.label}</span>
            <span class="amml-detail-tabs__count">{tab.count}</span>
        </button>
    {/each}
</div>

<style>
    .amml-detail-tabs {
        display: flex;
        align-items: center;
        gap: 28px;
    }

    .amml-detail-tabs__tab {
        display: flex;
        align-items: baseline;
        gap: 8px;
        padding: 0 0 8px;
        border: 0;
        border-bottom: 2px solid transparent;
        background: none;
        color: var(--color-rad-faint);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-small);
        line-height: 18px;
        cursor: pointer;
    }

    .amml-detail-tabs__label {
        letter-spacing: var(--tracking-rad-label);
        text-transform: uppercase;
    }

    .amml-detail-tabs__tab--on {
        border-bottom-color: var(--color-rad-brand-lift);
        color: var(--color-rad-tx);
    }

    .amml-detail-tabs__tab--on .amml-detail-tabs__count {
        color: var(--color-rad-brand-lift);
    }

    .amml-detail-tabs__tab:focus-visible {
        outline: 2px solid var(--color-rad-brand-lift);
        outline-offset: 4px;
    }
</style>
