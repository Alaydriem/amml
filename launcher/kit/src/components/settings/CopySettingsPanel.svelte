<script lang="ts">
    import Button from "../primitives/Button.svelte";
    import Panel from "../primitives/Panel.svelte";
    import PanelRow from "../primitives/PanelRow.svelte";
    import type { CopySettingsPanelProps } from "./CopySettingsPanel";

    let { text, onopen }: CopySettingsPanelProps = $props();
</script>

<Panel heading={text.heading}>
    <PanelRow size="sm">
        {#snippet title()}{text.note}{/snippet}
        {#snippet aside()}<Button variant="secondary" onclick={() => onopen?.()}>{text.open}</Button>{/snippet}
    </PanelRow>
</Panel>
