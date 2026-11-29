<script module lang="ts">
    import type { GalleryMeta } from "../Gallery";
    export const meta: GalleryMeta = { title: "04b New instance mods", group: "Screens", order: 4.5, frame: true };
</script>

<script lang="ts">
    import { ShellFixtures } from "../../src/fixtures/shell";
    import { en } from "../../src/text/en";
    import { AppFrame, StatusBar, TitleBar } from "../../src/components/shell";
    import NewInstanceModsScreen from "../../src/screens/NewInstanceModsScreen.svelte";
    import { NewInstanceModsScreenRules } from "../../src/screens/NewInstanceModsScreen";
    import { InstanceFixtures } from "../../src/fixtures/instances";
    import { newInstanceModsEn } from "../../src/text/en/newInstanceMods";

    const mods = InstanceFixtures.newInstanceMods;
    let selected = $state(NewInstanceModsScreenRules.initial(mods));
</script>

<AppFrame>
    {#snippet titlebar()}
        <TitleBar
            text={en.shell.titleBar}
            registryFetched={ShellFixtures.registryFetched}
        />
    {/snippet}
    <NewInstanceModsScreen
        {mods}
        {selected}
        loading={false}
        canCreate={true}
        text={newInstanceModsEn}
        ontoggle={(id, checked) => (selected = NewInstanceModsScreenRules.toggle(mods, selected, id, checked))}
    />
    {#snippet statusbar()}
        <StatusBar
            text={en.shell.statusBar}
            version={ShellFixtures.launcherVersion}
            dataPath={ShellFixtures.dataPath}
            storeVersion={ShellFixtures.storeVersion}
        />
    {/snippet}
</AppFrame>
