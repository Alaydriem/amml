<script module lang="ts">
    import type { GalleryMeta } from "../Gallery";
    export const meta: GalleryMeta = { title: "07f Stream Deck", group: "Screens", order: 14.5, frame: true };
</script>

<script lang="ts">
    import { ShellFixtures } from "../../src/fixtures/shell";
    import { en } from "../../src/text/en";
    import { AppFrame, SettingsLayout, SettingsNav, StatusBar, TitleBar } from "../../src/components/shell";
    import { SettingsFixtures } from "../../src/fixtures/settings";
    import { SettingsPages } from "../SettingsPages";
    import StreamDeckSettingsScreen from "../../src/screens/StreamDeckSettingsScreen.svelte";
    import { streamDeckSettingsEn } from "../../src/text/en/streamDeckSettings";

    let enabled = $state(true);
    let defaultInstance = $state<string | null>(SettingsFixtures.streamDeckDefault);
</script>

<AppFrame>
    {#snippet titlebar()}
        <TitleBar
            text={en.shell.titleBar}
            registryFetched={ShellFixtures.registryFetched}
        />
    {/snippet}
    <SettingsLayout>
        {#snippet nav()}
            <SettingsNav text={en.shell.settingsNav} items={en.shell.settingsSections} value="streamdeck" onchange={SettingsPages.open} />
        {/snippet}
        <StreamDeckSettingsScreen
            {enabled}
            url={SettingsFixtures.streamDeckUrl}
            pairing={SettingsFixtures.streamDeckPairing}
            instances={SettingsFixtures.streamDeckInstances}
            {defaultInstance}
            text={streamDeckSettingsEn}
            onenabledchange={(on) => (enabled = on)}
            ondefaultchange={(name) => (defaultInstance = name)}
        />
    </SettingsLayout>
    {#snippet statusbar()}
        <StatusBar
            text={en.shell.statusBar}
            version={ShellFixtures.launcherVersion}
            dataPath={ShellFixtures.dataPath}
            storeVersion={ShellFixtures.storeVersion}
        />
    {/snippet}
</AppFrame>
