<script lang="ts">
    import Eyebrow from "../primitives/Eyebrow.svelte";
    import type { WorldTableProps } from "./WorldTable";
    import WorldRow from "./WorldRow.svelte";

    let { worlds, text, menuItems, onmenu }: WorldTableProps = $props();
    const menus = $derived((menuItems?.length ?? 0) > 0);

    let open = $state<string | null>(null);
</script>

<div class="amml-world-table" role="table" aria-label={text.tableLabel}>
    <div role="rowgroup">
        <div class="amml-world-table__head" role="row">
            <span class="amml-world-table__icon" role="columnheader"></span>
            <span class="amml-world-table__name" role="columnheader"><Eyebrow size="sm">{text.columns.world}</Eyebrow></span>
            <span class="amml-world-table__count" role="columnheader"><Eyebrow size="sm">{text.columns.resourcePacks}</Eyebrow></span>
            <span class="amml-world-table__count" role="columnheader"><Eyebrow size="sm">{text.columns.behaviorPacks}</Eyebrow></span>
            <span class="amml-world-table__time" role="columnheader"><Eyebrow size="sm">{text.columns.lastPlayed}</Eyebrow></span>
            {#if menus}<span class="amml-world-table__menu" role="columnheader"></span>{/if}
        </div>
    </div>
    <div class="amml-world-table__rows" role="rowgroup">
        {#each worlds as world (world.id)}
            <WorldRow
                {world}
                text={text.row}
                open={open === world.id}
                {menuItems}
                {onmenu}
                ontoggle={(id) => (open = open === id ? null : id)}
            />
        {/each}
    </div>
</div>

<style>
    .amml-world-table {
        display: flex;
        flex: 1 1 0;
        flex-direction: column;
        min-height: 0;
    }

    .amml-world-table__head {
        display: flex;
        align-items: center;
        gap: 20px;
        padding: 8px 4px;
        border-bottom: 1px solid var(--color-rad-line);
    }

    .amml-world-table__icon {
        flex-shrink: 0;
        width: 48px;
    }

    .amml-world-table__name {
        flex: 1 1 0;
    }

    .amml-world-table__count {
        flex-shrink: 0;
        width: 110px;
    }

    .amml-world-table__time {
        flex-shrink: 0;
        width: 162px;
    }

    .amml-world-table__menu {
        flex-shrink: 0;
        width: 32px;
    }

    .amml-world-table__rows {
        flex: 1 1 0;
        min-height: 0;
        overflow-y: auto;
    }
</style>
