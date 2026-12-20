<script lang="ts">
    import { Template } from "../../text/Template";
    import Menu from "../primitives/Menu.svelte";
    import { PackRowRules, type PackRowProps } from "./PackRow";

    let { pack, text, menuItems, onmenu }: PackRowProps = $props();
</script>

<div class="amml-pack-row" role="row">
    <span class="amml-pack-row__icon amml-pack-row__icon--{pack.kind ?? 'none'}" role="cell" aria-hidden="true"></span>
    <span class="amml-pack-row__name" role="cell">
        <span class="amml-pack-row__title">{pack.name}</span>
        <span class="amml-pack-row__sub">{PackRowRules.subline(pack, text)}</span>
    </span>
    <span class="amml-pack-row__kind amml-pack-row__kind--{pack.kind ?? 'none'}" role="cell">
        {pack.kind === undefined ? text.noVersion : text.kinds[pack.kind]}
    </span>
    <span class="amml-pack-row__version" role="cell">{pack.version ?? text.noVersion}</span>
    <span class="amml-pack-row__where" role="cell">{PackRowRules.where(pack, text)}</span>
    {#if menuItems && menuItems.length > 0}
        <span class="amml-pack-row__menu" role="cell">
            <Menu items={menuItems} label={Template.fill(text.menuLabel, { name: pack.name })} onselect={(itemId) => onmenu?.(pack.id, itemId)} />
        </span>
    {/if}
</div>

<style>
    .amml-pack-row {
        display: flex;
        align-items: center;
        gap: 20px;
        padding: 12px 4px;
        border-bottom: 1px solid var(--color-rad-line);
    }

    .amml-pack-row__icon {
        flex-shrink: 0;
        width: 32px;
        height: 32px;
        margin-right: 16px;
        border-radius: var(--radius-rad-sm);
        background: var(--color-rad-panel);
        box-shadow: inset 0 0 0 1px var(--color-rad-line-2);
    }

    .amml-pack-row__icon--resource {
        background: linear-gradient(135deg, var(--color-spectrum-02), var(--color-spectrum-03));
    }

    .amml-pack-row__icon--behavior {
        background: linear-gradient(135deg, var(--color-spectrum-04), var(--color-spectrum-05));
    }

    .amml-pack-row__name {
        display: flex;
        flex: 1 1 0;
        flex-direction: column;
        gap: 2px;
        min-width: 0;
    }

    .amml-pack-row__title {
        color: var(--color-rad-tx);
        font-size: var(--text-rad-lead);
        font-weight: var(--font-weight-rad-strong);
        line-height: 22px;
    }

    .amml-pack-row__sub {
        color: var(--color-rad-faint);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-mono);
        line-height: 16px;
    }

    .amml-pack-row__kind {
        flex-shrink: 0;
        width: 110px;
        color: var(--color-rad-faint);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-label);
        letter-spacing: var(--tracking-rad-tag);
        line-height: 16px;
        text-transform: uppercase;
    }

    .amml-pack-row__kind--resource {
        color: var(--color-rad-brand-lift);
    }

    .amml-pack-row__kind--behavior {
        color: var(--color-spectrum-05);
    }

    .amml-pack-row__version {
        flex-shrink: 0;
        width: 110px;
        color: var(--color-rad-dim);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-body-sm);
        line-height: 18px;
    }

    .amml-pack-row__menu {
        display: flex;
        flex-shrink: 0;
        justify-content: center;
        width: 32px;
    }

    .amml-pack-row__where {
        flex-shrink: 0;
        width: 162px;
        color: var(--color-rad-dim);
        font-size: var(--text-rad-body-sm);
        line-height: 18px;
    }
</style>
