<script lang="ts">
    import ConfirmDialog from "../components/dialogs/ConfirmDialog.svelte";
    import Button from "../components/primitives/Button.svelte";
    import Panel from "../components/primitives/Panel.svelte";
    import PanelRow from "../components/primitives/PanelRow.svelte";
    import Select from "../components/primitives/Select.svelte";
    import Toggle from "../components/primitives/Toggle.svelte";
    import { StreamDeckSettingsScreenRules, type StreamDeckSettingsScreenProps } from "./StreamDeckSettingsScreen";

    let {
        enabled,
        url,
        pairing,
        instances,
        defaultInstance,
        text,
        onenabledchange,
        oncopypairing,
        onrotate,
        ondefaultchange,
    }: StreamDeckSettingsScreenProps = $props();

    let confirming = $state(false);
    const missing = $derived(
        instances === null ? null : StreamDeckSettingsScreenRules.missing(instances, defaultInstance),
    );
</script>

<Panel heading={text.heading}>
    <PanelRow>
        {#snippet title()}{text.allowLabel}{/snippet}
        {#snippet detail()}{#if !enabled}{text.offNote}{/if}{/snippet}
        {#snippet aside()}
            <Toggle checked={enabled} label={text.allowLabel} onchange={(on) => onenabledchange?.(on)} />
        {/snippet}
    </PanelRow>
    {#if enabled && url}
        <PanelRow size="sm">
            {#snippet title()}{text.hubAddress}{/snippet}
            {#snippet aside()}<code>{url}</code>{/snippet}
        </PanelRow>
    {/if}
    {#if enabled}
        <div class="amml-stream-deck__actions">
            {#if pairing !== undefined}
                <Button variant="secondary" onclick={() => oncopypairing?.(pairing)}>{text.copyPairing}</Button>
            {/if}
            <Button variant="danger" onclick={() => (confirming = true)}>{text.rotate}</Button>
        </div>
    {/if}
</Panel>

{#if instances !== null}
    <Panel heading={text.defaultHeading}>
        <PanelRow>
            {#snippet title()}{text.defaultLabel}{/snippet}
            {#snippet detail()}
                {#if missing === null}
                    {text.defaultNote}
                {:else}
                    <span class="amml-stream-deck__missing">{text.missingNote.replace("{name}", () => missing ?? "")}</span>
                {/if}
            {/snippet}
            {#snippet aside()}
                <Select
                    label={text.defaultLabel}
                    options={StreamDeckSettingsScreenRules.options(instances, defaultInstance, text)}
                    value={defaultInstance ?? ""}
                    onchange={(id) => ondefaultchange?.(id === "" ? null : id)}
                />
            {/snippet}
        </PanelRow>
    </Panel>
{/if}

{#if confirming}
    <ConfirmDialog
        open
        text={text.rotateConfirm}
        confirmVariant="danger"
        onconfirm={() => {
            confirming = false;
            onrotate?.();
        }}
        oncancel={() => (confirming = false)}
    />
{/if}

<style>
    .amml-stream-deck__actions {
        display: flex;
        flex-wrap: wrap;
        gap: 10px;
        padding: 14px 18px;
    }

    .amml-stream-deck__missing {
        color: var(--color-rad-warn);
    }
</style>
