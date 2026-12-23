<script module lang="ts">
    import type { GalleryMeta } from "../Gallery";
    export const meta: GalleryMeta = { title: "06w Instance detail / Old mod manager", group: "Screens", order: 6.23, frame: true };
</script>

<script lang="ts">
    import { ShellFixtures } from "../../src/fixtures/shell";
    import { en } from "../../src/text/en";
    import { AppFrame, StatusBar, TitleBar } from "../../src/components/shell";
    import { InstanceHeader } from "../../src/components/instances";
    import Button from "../../src/components/primitives/Button.svelte";
    import Callout from "../../src/components/primitives/Callout.svelte";
    import InstanceDetailScreen from "../../src/screens/InstanceDetailScreen.svelte";
    import { ModFixtures } from "../../src/fixtures/mods";
    import { InstanceFixtures } from "../../src/fixtures/instances";
    import { instanceDetailEn } from "../../src/text/en/instanceDetail";
    import { instanceHeaderEn } from "../../src/text/en/instances";

    const instance = InstanceFixtures.instances[0]!;
</script>

<AppFrame>
    {#snippet titlebar()}
        <TitleBar text={en.shell.titleBar} registryFetched={ShellFixtures.registryFetched} />
    {/snippet}
    <InstanceDetailScreen mods={ModFixtures.installed} text={instanceDetailEn}>
        {#snippet header()}
            <InstanceHeader {instance} text={instanceHeaderEn} />
        {/snippet}
        {#snippet notice()}
            <Callout tone="warn">
                <span>The mod manager is too old for this AMML. Mods cannot show their windows and overlays until you update it.</span>
                <Button variant="secondary">
                    {#snippet children()}Update the mod manager{/snippet}
                </Button>
            </Callout>
        {/snippet}
    </InstanceDetailScreen>
    {#snippet statusbar()}
        <StatusBar
            text={en.shell.statusBar}
            version={ShellFixtures.launcherVersion}
            dataPath={ShellFixtures.dataPath}
            storeVersion={ShellFixtures.storeVersion}
        />
    {/snippet}
</AppFrame>
