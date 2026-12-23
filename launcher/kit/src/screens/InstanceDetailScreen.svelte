<script lang="ts">
    import DetailTabs from "../components/instances/DetailTabs.svelte";
    import ModTable from "../components/mods/ModTable.svelte";
    import PackTable from "../components/data/PackTable.svelte";
    import WorldTable from "../components/data/WorldTable.svelte";
    import WhereLine from "../components/data/WhereLine.svelte";
    import DropHint from "../components/import/DropHint.svelte";
    import Button from "../components/primitives/Button.svelte";
    import SearchField from "../components/primitives/SearchField.svelte";
    import { Template } from "../text/Template";
    import { InstanceDetailScreenRules, type InstanceDetailScreenProps, type InstanceDetailTab } from "./InstanceDetailScreen";

    let {
        mods,
        text,
        header,
        overlay,
        notice,
        tab = "mods",
        worlds = [],
        packs = [],
        where,
        onupdateall,
        onadd,
        ontoggle,
        onmenu,
        onupdate,
        ontab,
        onopenfolder,
        onimport,
        onworldmenu,
        onpackmenu,
        query = "",
        onsearch,
    }: InstanceDetailScreenProps = $props();

    const tableText = $derived(InstanceDetailScreenRules.tableText(text, mods));
    const tabs = $derived(InstanceDetailScreenRules.tabs(text, mods.length, worlds.length, packs.length));
    const shownWorlds = $derived(InstanceDetailScreenRules.worldsShown(worlds, query));
    const shownPacks = $derived(InstanceDetailScreenRules.packsShown(packs, query));
    const searchLabel = $derived(tab === "worlds" ? text.search.worlds : text.search.packs);
    // the line that says the search found nothing; only when the list has rows to search
    const noMatch = $derived.by(() => {
        if (tab === "worlds" && worlds.length > 0 && shownWorlds.length === 0) return text.search.noWorlds;
        if (tab === "packs" && packs.length > 0 && shownPacks.length === 0) return text.search.noPacks;
        return null;
    });
</script>

<div class="amml-instance-detail">
    {@render header()}
    <div class="amml-instance-detail__body">
        <div class="amml-instance-detail__bar">
            <DetailTabs {tabs} value={tab} label={text.tabs.label} onchange={(id) => ontab?.(id as InstanceDetailTab)} />
            {#if tab !== "mods"}
                <div class="amml-instance-detail__actions">
                    <div class="amml-instance-detail__search">
                        <SearchField value={query} label={searchLabel} placeholder={searchLabel} oninput={onsearch} />
                    </div>
                    <Button variant="secondary" onclick={() => onopenfolder?.(tab)}>
                        {#snippet children()}{tab === "worlds" ? text.openWorldsFolder : text.openPacksFolder}{/snippet}
                    </Button>
                    <Button variant="primary" icon="download" onclick={() => onimport?.()}>
                        {#snippet children()}{text.import}{/snippet}
                    </Button>
                </div>
            {/if}
        </div>
        {#if tab !== "mods" && where !== undefined}
            <WhereLine {...where} />
        {/if}
        {#if tab === "mods"}
            {#if notice}
                <div class="amml-instance-detail__notice">{@render notice()}</div>
            {/if}
            <ModTable {mods} text={tableText} menuItems={text.menu} {onupdateall} {onadd} {ontoggle} {onmenu} {onupdate} />
        {:else if tab === "worlds"}
            <WorldTable worlds={shownWorlds} text={text.worlds} menuItems={text.worldMenu} onmenu={onworldmenu} />
        {:else}
            <PackTable packs={shownPacks} text={text.packs} menuItems={text.packMenu} onmenu={onpackmenu} />
        {/if}
        {#if noMatch !== null}
            <p class="amml-instance-detail__no-match">{Template.fill(noMatch, { query: query.trim() })}</p>
        {/if}
        {#if tab !== "mods"}
            <DropHint text={text.dropHint} />
        {/if}
        {@render overlay?.()}
    </div>
</div>

<style>
    .amml-instance-detail {
        display: flex;
        flex: 1 1 0;
        flex-direction: column;
        min-height: 0;
        padding: 22px 40px 0;
    }

    .amml-instance-detail__body {
        position: relative;
        display: flex;
        flex: 1 1 0;
        flex-direction: column;
        min-height: 0;
    }

    .amml-instance-detail__bar {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 20px 0 12px;
    }

    .amml-instance-detail__actions {
        display: flex;
        align-items: center;
        gap: 10px;
    }

    .amml-instance-detail__search {
        width: 240px;
    }

    .amml-instance-detail__notice {
        margin-bottom: 12px;
    }

    .amml-instance-detail__notice :global(.amml-callout) {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 16px;
    }

    .amml-instance-detail__no-match {
        margin: 0;
        padding: 24px 4px;
        color: var(--color-rad-faint);
        font-size: var(--text-rad-body-sm);
    }
</style>
