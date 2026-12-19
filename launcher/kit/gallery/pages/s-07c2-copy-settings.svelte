<script module lang="ts">
    import type { GalleryMeta } from "../Gallery";
    export const meta: GalleryMeta = { title: "07c Copy mod settings", group: "Screens", order: 12.5, frame: false };
</script>

<script lang="ts">
    import { SettingsFixtures } from "../../src/fixtures/settings";
    import CopySettingsWizard from "../../src/screens/CopySettingsWizard.svelte";
    import CopySettingsPanel from "../../src/components/settings/CopySettingsPanel.svelte";
    import { sharedDataSettingsEn } from "../../src/text/en/sharedDataSettings";

    const text = sharedDataSettingsEn.copyWizard;
    const instances = SettingsFixtures.copyInstances;
    // `?sheet=<name>` draws one sheet alone, for a screenshot of it
    const only = new URLSearchParams(location.search).get("sheet");
    const shown = (name: string) => only === null || only === name;
</script>

<div class="sheet">
    {#if shown("panel")}
        <section data-sheet="panel">
            <CopySettingsPanel text={sharedDataSettingsEn.copySettings} />
        </section>
    {/if}
    {#if shown("step-1")}
        <section data-sheet="step-1">
            <CopySettingsWizard inline open step={1} {instances} from="1.26.70.03" to={null} {text} />
        </section>
    {/if}
    {#if shown("step-2")}
        <section data-sheet="step-2">
            <CopySettingsWizard inline open step={2} {instances} from="1.26.70.03" to="1.26.65.01" {text} />
        </section>
    {/if}
    {#if shown("step-3")}
        <section data-sheet="step-3">
            <CopySettingsWizard
                inline
                open
                step={3}
                {instances}
                from="1.26.70.03"
                to="1.26.65.01"
                preview={SettingsFixtures.copyPreview}
                {text}
            />
        </section>
    {/if}
</div>

<style>
    .sheet {
        display: flex;
        flex-direction: column;
        gap: 24px;
        max-width: 560px;
        padding: 24px;
    }
</style>
