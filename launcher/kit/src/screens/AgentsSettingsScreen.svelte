<script lang="ts">
    import ConfirmDialog from "../components/dialogs/ConfirmDialog.svelte";
    import Button from "../components/primitives/Button.svelte";
    import Panel from "../components/primitives/Panel.svelte";
    import PanelRow from "../components/primitives/PanelRow.svelte";
    import Toggle from "../components/primitives/Toggle.svelte";
    import type { AgentsSettingsScreenProps } from "./AgentsSettingsScreen";

    let {
        enabled,
        hubUrl,
        pairingCommand,
        pairingJson,
        text,
        onenabledchange,
        oncopycommand,
        oncopyjson,
        onrotate,
    }: AgentsSettingsScreenProps = $props();

    let confirming = $state(false);
</script>

<Panel heading={text.heading}>
    <PanelRow>
        {#snippet title()}{text.allowLabel}{/snippet}
        {#snippet detail()}{#if !enabled}{text.offNote}{/if}{/snippet}
        {#snippet aside()}
            <Toggle checked={enabled} label={text.allowLabel} onchange={(on) => onenabledchange?.(on)} />
        {/snippet}
    </PanelRow>
    {#if enabled && hubUrl}
        <PanelRow size="sm">
            {#snippet title()}{text.hubAddress}{/snippet}
            {#snippet aside()}<code>{hubUrl}</code>{/snippet}
        </PanelRow>
    {/if}
    {#if enabled}
        <div class="amml-agents__actions">
            {#if pairingCommand !== undefined}
                <Button variant="secondary" onclick={() => oncopycommand?.(pairingCommand)}>{text.copyCommand}</Button>
            {/if}
            {#if pairingJson !== undefined}
                <Button variant="secondary" onclick={() => oncopyjson?.(pairingJson)}>{text.copyJson}</Button>
            {/if}
            <Button variant="danger" onclick={() => (confirming = true)}>{text.rotate}</Button>
        </div>
    {/if}
</Panel>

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
    .amml-agents__actions {
        display: flex;
        flex-wrap: wrap;
        gap: 10px;
        padding: 14px 18px;
    }
</style>
