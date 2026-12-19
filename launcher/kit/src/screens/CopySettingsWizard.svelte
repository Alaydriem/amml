<script lang="ts">
    import Button from "../components/primitives/Button.svelte";
    import Dialog from "../components/primitives/Dialog.svelte";
    import ChoiceList from "../components/setup/ChoiceList.svelte";
    import { Template } from "../text/Template";
    import { Units } from "../text/Units";
    import type { ChoiceItem } from "../model";
    import { CopySettingsWizardRules, type CopySettingsWizardProps } from "./CopySettingsWizard";

    let {
        open,
        step,
        instances,
        from,
        to,
        preview,
        text,
        inline = false,
        onfromchange,
        ontochange,
        onnext,
        onback,
        oncancel,
        oncopy,
    }: CopySettingsWizardProps = $props();

    const choices = $derived<ChoiceItem[]>(step === 1 ? instances : CopySettingsWizardRules.targets(instances, from));
    const picked = $derived(step === 1 ? from : to);
    const label = $derived(step === 1 ? text.fromLabel : text.toLabel);
</script>

<Dialog
    {open}
    {inline}
    size="lg"
    title={text.title}
    eyebrow={Template.fill(text.step, { current: String(step), total: String(CopySettingsWizardRules.STEPS) })}
    onclose={oncancel}
>
    {#if step < 3}
        <ChoiceList
            heading={label}
            {choices}
            value={picked ?? undefined}
            onchange={(id) => (step === 1 ? onfromchange : ontochange)?.(id)}
        />
        {#if step === 2 && from !== null}
            <p class="amml-copy-wizard__note">{Template.fill(text.sourceLeftOut, { name: from })}</p>
        {/if}
    {:else}
        <p class="amml-copy-wizard__note">{Template.fill(text.fromTo, { from: from ?? "", to: to ?? "" })}</p>
        {#if preview === undefined}
            <p class="amml-copy-wizard__note" aria-busy="true">{text.loading}</p>
        {:else}
            {#if preview.copied.length === 0}
                <p class="amml-copy-wizard__note">{text.nothing}</p>
            {:else}
                <p class="amml-copy-wizard__heading">{Template.fill(text.replaced, { to: to ?? "" })}</p>
                <ul class="amml-copy-wizard__rows" aria-label={Template.fill(text.replaced, { to: to ?? "" })}>
                    {#each preview.copied as row (row.id)}
                        <li class="amml-copy-wizard__row">
                            <span>{row.name}</span>
                            <span class="amml-copy-wizard__meta">{row.parts.join(", ")} · {Units.en.size(row.bytes)}</span>
                        </li>
                    {/each}
                </ul>
            {/if}
            {#if preview.notCopied.length > 0}
                <p class="amml-copy-wizard__heading">{text.notCopied}</p>
                <ul class="amml-copy-wizard__rows" aria-label={text.notCopied}>
                    {#each preview.notCopied as row (row.id)}
                        <li class="amml-copy-wizard__row">
                            <span>{row.name}</span>
                            <span class="amml-copy-wizard__meta">{CopySettingsWizardRules.reason(text, row, to ?? "")}</span>
                        </li>
                    {/each}
                </ul>
            {/if}
        {/if}
    {/if}
    {#snippet actions()}
        {#if step > 1}
            <Button variant="ghost" onclick={() => onback?.()}>{text.back}</Button>
        {/if}
        <Button variant="ghost" onclick={() => oncancel?.()}>{text.cancel}</Button>
        {#if step < 3}
            <Button variant="primary" disabled={!CopySettingsWizardRules.canNext(step, from, to)} onclick={() => onnext?.()}>
                {text.next}
            </Button>
        {:else}
            <Button variant="primary" disabled={!CopySettingsWizardRules.canCopy(step, preview)} onclick={() => oncopy?.()}>
                {text.copy}
            </Button>
        {/if}
    {/snippet}
</Dialog>

<style>
    .amml-copy-wizard__note,
    .amml-copy-wizard__heading {
        margin: 12px 0 0;
        color: var(--color-rad-faint);
        font-size: var(--text-rad-body-sm);
    }

    .amml-copy-wizard__heading {
        color: var(--color-rad-tx);
    }

    .amml-copy-wizard__rows {
        display: flex;
        flex-direction: column;
        gap: 6px;
        margin: 8px 0 0;
        padding: 0;
        list-style: none;
    }

    .amml-copy-wizard__row {
        display: flex;
        justify-content: space-between;
        gap: 12px;
    }

    .amml-copy-wizard__meta {
        color: var(--color-rad-faint);
        font-size: var(--text-rad-small);
        text-align: right;
    }
</style>
