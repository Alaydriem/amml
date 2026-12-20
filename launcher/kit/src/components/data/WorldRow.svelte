<script lang="ts">
    import { Template } from "../../text/Template";
    import Menu from "../primitives/Menu.svelte";
    import { WorldRowRules, type WorldRowProps } from "./WorldRow";

    let { world, text, open, menuItems, ontoggle, onmenu }: WorldRowProps = $props();

    const counts = $derived(WorldRowRules.counts(world));
</script>

<div class="amml-world-row" class:amml-world-row--open={open} role="row">
    <div class="amml-world-row__line">
        <button
            type="button"
            class="amml-world-row__main"
            aria-expanded={open}
            aria-label={Template.fill(text.expandLabel, { name: world.name })}
            onclick={() => ontoggle?.(world.id)}
        >
            <span class="amml-world-row__icon" role="cell" aria-hidden="true"></span>
            <span class="amml-world-row__name" role="cell">
                <span class="amml-world-row__title">{world.name}</span>
                <span class="amml-world-row__sub">{WorldRowRules.subline(world, text)}</span>
            </span>
            <span class="amml-world-row__count" role="cell">{counts.resource}</span>
            <span class="amml-world-row__count" role="cell">{counts.behavior}</span>
            <span class="amml-world-row__time" role="cell">{world.lastPlayed ?? text.noTime}</span>
        </button>
        {#if menuItems && menuItems.length > 0}
            <span class="amml-world-row__menu" role="cell">
                <Menu items={menuItems} label={Template.fill(text.menuLabel, { name: world.name })} onselect={(itemId) => onmenu?.(world.id, itemId)} />
            </span>
        {/if}
    </div>
    {#if open}
        <div class="amml-world-row__packs">
            {#each world.packs as pack, index (index)}
                <div class="amml-world-row__pack" class:amml-world-row__pack--missing={pack.where === "missing"}>
                    <span class="amml-world-row__kind amml-world-row__kind--{pack.kind}">{text.kinds[pack.kind]}</span>
                    <span class="amml-world-row__pack-name">{pack.name}</span>
                    <span class="amml-world-row__pack-version">{pack.version}</span>
                    <span class="amml-world-row__where">{text.where[pack.where]}</span>
                </div>
            {/each}
        </div>
    {/if}
</div>

<style>
    .amml-world-row {
        border-bottom: 1px solid var(--color-rad-line);
    }

    .amml-world-row--open {
        background: color-mix(in oklab, var(--color-rad-void-2) 55%, transparent);
    }

    .amml-world-row__line {
        display: flex;
        align-items: center;
    }

    .amml-world-row__menu {
        display: flex;
        flex-shrink: 0;
        justify-content: center;
        width: 32px;
        margin-left: 20px;
    }

    .amml-world-row__main {
        display: flex;
        flex: 1 1 0;
        min-width: 0;
        align-items: center;
        gap: 20px;
        padding: 12px 4px;
        border: 0;
        background: none;
        color: inherit;
        text-align: left;
        cursor: pointer;
    }

    .amml-world-row__main:focus-visible {
        outline: 2px solid var(--color-rad-brand-lift);
        outline-offset: -2px;
    }

    .amml-world-row__icon {
        flex-shrink: 0;
        width: 48px;
        height: 32px;
        border-radius: var(--radius-rad-sm);
        background: linear-gradient(160deg, var(--color-spectrum-03) 0%, var(--color-spectrum-04) 45%, var(--color-spectrum-06) 46%, var(--color-rad-void-2) 100%);
        box-shadow: inset 0 0 0 1px var(--color-rad-line-2);
    }

    .amml-world-row__name {
        display: flex;
        flex: 1 1 0;
        flex-direction: column;
        gap: 2px;
        min-width: 0;
    }

    .amml-world-row__title {
        color: var(--color-rad-tx);
        font-size: var(--text-rad-lead);
        font-weight: var(--font-weight-rad-strong);
        line-height: 22px;
    }

    .amml-world-row__sub {
        color: var(--color-rad-faint);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-mono);
        line-height: 16px;
    }

    .amml-world-row__count {
        flex-shrink: 0;
        width: 110px;
        color: var(--color-rad-dim);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-body-sm);
        line-height: 18px;
    }

    .amml-world-row__time {
        flex-shrink: 0;
        width: 162px;
        color: var(--color-rad-faint);
        font-size: var(--text-rad-body-sm);
        line-height: 18px;
    }

    .amml-world-row__packs {
        display: flex;
        flex-direction: column;
        padding: 0 4px 10px 72px;
    }

    .amml-world-row__pack {
        display: flex;
        align-items: center;
        gap: 20px;
        padding-block: 7px;
    }

    .amml-world-row__kind {
        flex-shrink: 0;
        width: 86px;
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-label);
        letter-spacing: var(--tracking-rad-tag);
        line-height: 16px;
        text-transform: uppercase;
    }

    .amml-world-row__kind--resource {
        color: var(--color-rad-brand-lift);
    }

    .amml-world-row__kind--behavior {
        color: var(--color-spectrum-05);
    }

    .amml-world-row__pack-name {
        flex: 1 1 0;
        min-width: 0;
        color: var(--color-rad-tx);
        font-size: var(--text-rad-body-sm);
        line-height: 18px;
    }

    .amml-world-row__pack-version,
    .amml-world-row__where {
        flex-shrink: 0;
        color: var(--color-rad-faint);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-mono);
        line-height: 16px;
    }

    .amml-world-row__pack-version {
        width: 240px;
    }

    .amml-world-row__where {
        width: 182px;
    }

    .amml-world-row__pack--missing .amml-world-row__where {
        color: var(--color-rad-warn);
    }
</style>
