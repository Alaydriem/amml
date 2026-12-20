<script lang="ts">
    import LoadingRow from "../components/catalog/LoadingRow.svelte";
    import ModResultRow from "../components/catalog/ModResultRow.svelte";
    import RichText from "../components/primitives/RichText.svelte";
    import BackLink from "../components/shell/BackLink.svelte";
    import PageHeader from "../components/shell/PageHeader.svelte";
    import StepIndicator from "../components/shell/StepIndicator.svelte";
    import WizardFooter from "../components/shell/WizardFooter.svelte";
    import { Template } from "../text/Template";
    import type { NewInstanceModsScreenProps } from "./NewInstanceModsScreen";

    let { mods, selected, loading, canCreate, notCopied = [], text, onback, ontoggle, oncreate }: NewInstanceModsScreenProps = $props();

    const placeholders = [1, 2, 3, 4, 5, 6];
    const create = $derived(loading ? text.createLoading : Template.plural(text.create, selected.length));
</script>

<div class="amml-screen">
    <div class="amml-screen__body">
        <div class="amml-screen__back">
            <BackLink label={text.back} onclick={onback} />
        </div>
        <div class="amml-screen__step">
            <StepIndicator total={2} current={2} template={text.step} />
        </div>
        <div class="amml-screen__title">
            <PageHeader>
                {#snippet title()}<RichText parts={Template.parts(text.title)} />{/snippet}
            </PageHeader>
            <p class="amml-screen__intro"><RichText parts={Template.parts(text.intro)} /></p>
        </div>
        <div class="amml-screen__scroll">
            <ul class="amml-screen__list" aria-label={loading ? text.loading : text.listLabel} aria-busy={loading}>
                {#if loading}
                    {#each placeholders as placeholder (placeholder)}
                        <li class="amml-screen__loading"><LoadingRow /></li>
                    {/each}
                {:else}
                    {#each mods as card (card.id)}
                        <ModResultRow
                            {card}
                            checked={selected.includes(card.id)}
                            text={text.row}
                            onchange={ontoggle}
                            onactivate={(id) => ontoggle?.(id, !selected.includes(id))}
                        />
                    {/each}
                {/if}
            </ul>
        </div>
        {#if !loading && notCopied.length > 0}
            <p class="amml-screen__not-copied" role="status">
                {Template.fill(text.notCopied, { names: notCopied.join(", ") })}
            </p>
        {/if}
    </div>
    <WizardFooter
        text={{ secondary: text.back, primary: create }}
        primaryDisabled={!canCreate}
        onsecondary={onback}
        onprimary={oncreate}
    />
</div>

<style>
    .amml-screen {
        display: flex;
        flex: 1;
        flex-direction: column;
        min-height: 0;
    }

    .amml-screen__body {
        display: flex;
        flex: 1;
        flex-direction: column;
        min-height: 0;
        padding: 22px 40px 0;
    }

    .amml-screen__back {
        padding-bottom: 14px;
    }

    .amml-screen__step {
        padding-bottom: 12px;
    }

    .amml-screen__title {
        padding-bottom: 22px;
    }

    .amml-screen__intro {
        max-width: 640px;
        margin: 12px 0 0;
        color: var(--color-rad-dim);
    }

    .amml-screen__scroll {
        flex: 1;
        min-height: 0;
        overflow-y: auto;
    }

    .amml-screen__list {
        margin: 0;
        padding: 0;
        list-style: none;
    }

    .amml-screen__not-copied {
        max-width: 640px;
        margin: 12px 0;
        color: var(--color-rad-warn);
        font-size: var(--text-rad-body-sm);
    }

    .amml-screen__loading {
        display: block;
    }
</style>
