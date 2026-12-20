<script lang="ts">
    import Button from "../components/primitives/Button.svelte";
    import EmptyState from "../components/primitives/EmptyState.svelte";
    import RichText from "../components/primitives/RichText.svelte";
    import DropZone from "../components/import/DropZone.svelte";
    import InstanceList from "../components/instances/InstanceList.svelte";
    import UpdatesBanner from "../components/instances/UpdatesBanner.svelte";
    import PageHeader from "../components/shell/PageHeader.svelte";
    import { Template } from "../text/Template";
    import { InstancesScreenRules, type InstancesScreenProps } from "./InstancesScreen";

    let {
        instances,
        loaded = true,
        text,
        menuItems,
        dropping = false,
        dropText,
        dropTarget = null,
        dropChoose,
        onnew,
        onreview,
        onlaunch,
        onopen,
        onmenu,
    }: InstancesScreenProps = $props();

    const rows = $derived(dropChoose !== undefined);

    const totals = $derived(InstancesScreenRules.updateTotals(instances));
</script>

<div class="amml-screen">
    <div class="amml-screen__head">
        <PageHeader eyebrow={Template.fill(text.eyebrow, { count: instances.length })}>
            {#snippet title()}<RichText parts={Template.parts(text.title)} />{/snippet}
            {#snippet actions()}
                <Button variant="primary" icon="plus" onclick={onnew}>{text.newInstance}</Button>
            {/snippet}
        </PageHeader>
    </div>
    {#if !loaded}
        <!-- the first read has not ended: an empty list here would be a guess -->
    {:else if instances.length === 0}
        <div class="amml-screen__empty">
            <EmptyState title={text.empty.title}>
                {#snippet body()}{text.empty.body}{/snippet}
            </EmptyState>
            {#if dropText}<DropZone active={dropping} text={dropText} />{/if}
        </div>
    {:else}
        {#if totals.updates > 0}
            <div class="amml-screen__banner">
                <UpdatesBanner updates={totals.updates} instances={totals.instances} text={text.banner} {onreview} />
            </div>
        {/if}
        <div class="amml-screen__list">
            <InstanceList
                {instances}
                text={text.row}
                {menuItems}
                label={text.listLabel}
                {onlaunch}
                {onopen}
                {onmenu}
                dropping={rows && dropping}
                {dropTarget}
            />
            {#if rows && dropping}
                <div class="amml-screen__choose" class:amml-screen__choose--on={dropTarget === null} data-drop-choose>
                    {dropChoose}
                </div>
            {:else if !rows && dropText}
                <DropZone active={dropping} text={dropText} />
            {/if}
        </div>
    {/if}
</div>

<style>
    .amml-screen {
        display: flex;
        flex: 1;
        flex-direction: column;
        min-height: 0;
        padding: 34px 40px 0;
    }

    .amml-screen__head {
        padding-bottom: 22px;
    }

    .amml-screen__banner {
        margin-bottom: 18px;
    }

    .amml-screen__empty {
        position: relative;
        border-top: 1px solid var(--color-rad-line);
    }

    .amml-screen__choose {
        display: flex;
        align-items: center;
        justify-content: center;
        min-height: 120px;
        margin: 14px 0 16px;
        padding: 16px;
        border: 1px dashed var(--color-rad-line-2);
        border-radius: var(--radius-rad-card);
        color: var(--color-rad-faint);
        font-size: var(--text-rad-body-sm);
        line-height: 20px;
        text-align: center;
    }

    .amml-screen__choose--on {
        border: 2px dashed var(--color-rad-brand-lift);
        background: var(--color-rad-brand-wash);
        color: var(--color-rad-tx);
    }

    .amml-screen__list {
        position: relative;
        flex: 1;
        min-height: 0;
        overflow-y: auto;
    }
</style>
