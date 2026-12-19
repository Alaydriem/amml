<script lang="ts">
    import Eyebrow from "../primitives/Eyebrow.svelte";
    import type { PackTableProps } from "./PackTable";
    import PackRow from "./PackRow.svelte";

    let { packs, text, menuItems, onmenu }: PackTableProps = $props();
    const menus = $derived((menuItems?.length ?? 0) > 0);
</script>

<div class="amml-pack-table" role="table" aria-label={text.tableLabel}>
    <div role="rowgroup">
        <div class="amml-pack-table__head" role="row">
            <span class="amml-pack-table__icon" role="columnheader"></span>
            <span class="amml-pack-table__name" role="columnheader"><Eyebrow size="sm">{text.columns.pack}</Eyebrow></span>
            <span class="amml-pack-table__col" role="columnheader"><Eyebrow size="sm">{text.columns.kind}</Eyebrow></span>
            <span class="amml-pack-table__col" role="columnheader"><Eyebrow size="sm">{text.columns.version}</Eyebrow></span>
            <span class="amml-pack-table__where" role="columnheader"><Eyebrow size="sm">{text.columns.where}</Eyebrow></span>
            {#if menus}<span class="amml-pack-table__menu" role="columnheader"></span>{/if}
        </div>
    </div>
    <div class="amml-pack-table__rows" role="rowgroup">
        {#each packs as pack (pack.id)}
            <PackRow {pack} text={text.row} {menuItems} {onmenu} />
        {/each}
    </div>
</div>

<style>
    .amml-pack-table {
        display: flex;
        flex: 1 1 0;
        flex-direction: column;
        min-height: 0;
    }

    .amml-pack-table__head {
        display: flex;
        align-items: center;
        gap: 20px;
        padding: 8px 4px;
        border-bottom: 1px solid var(--color-rad-line);
    }

    .amml-pack-table__icon {
        flex-shrink: 0;
        width: 48px;
    }

    .amml-pack-table__name {
        flex: 1 1 0;
    }

    .amml-pack-table__col {
        flex-shrink: 0;
        width: 110px;
    }

    .amml-pack-table__where {
        flex-shrink: 0;
        width: 162px;
    }

    .amml-pack-table__menu {
        flex-shrink: 0;
        width: 32px;
    }

    .amml-pack-table__rows {
        flex: 1 1 0;
        min-height: 0;
        overflow-y: auto;
    }
</style>
