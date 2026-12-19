<script module lang="ts">
    import type { GalleryMeta } from "../Gallery";
    export const meta: GalleryMeta = { title: "06s Drop on the instance page", group: "Screens", order: 6.19, frame: true };
</script>

<script lang="ts">
    import { ShellFixtures } from "../../src/fixtures/shell";
    import { en } from "../../src/text/en";
    import { AppFrame, StatusBar, TitleBar } from "../../src/components/shell";
    import { InstanceHeader } from "../../src/components/instances";
    import InstanceDetailScreen from "../../src/screens/InstanceDetailScreen.svelte";
    import { DropZone } from "../../src/components/import";
    import { dropZoneEn } from "../../src/text/en/importReview";
    import { ModFixtures } from "../../src/fixtures/mods";
    import { DataFixtures } from "../../src/fixtures/data";
    import { InstanceFixtures } from "../../src/fixtures/instances";
    import { instanceDetailEn } from "../../src/text/en/instanceDetail";
    import { instanceHeaderEn } from "../../src/text/en/instances";

    const instance = InstanceFixtures.instances[0]!;
    let mods = $state(ModFixtures.installed);

    function toggle(id: string, enabled: boolean) {
        mods = mods.map((mod) => (mod.id === id ? { ...mod, enabled } : mod));
    }

    function update(id: string) {
        mods = mods.map((mod) => (mod.id === id ? { ...mod, installedVersion: mod.availableVersion ?? mod.installedVersion } : mod));
    }

    function updateAll() {
        mods = mods.map((mod) => ({ ...mod, installedVersion: mod.availableVersion ?? mod.installedVersion }));
    }
</script>

<AppFrame>
    {#snippet titlebar()}
        <TitleBar
            text={en.shell.titleBar}
            registryFetched={ShellFixtures.registryFetched}
        />
    {/snippet}
    <div class="page">
    <InstanceDetailScreen
        {mods}
        text={instanceDetailEn}
        tab="worlds"
        worlds={DataFixtures.worlds}
        packs={DataFixtures.packs}
        where={{ text: { label: "Shared data.", body: "1.26.60.05-scenes and 1.26.52.3 see these worlds too." }, folder: "%LOCALAPPDATA%\\amml\\data" }}
        ontoggle={toggle}
        onupdate={update}
        onupdateall={updateAll}
    >
        {#snippet overlay()}
            <DropZone
                active
                text={dropZoneEn}
                target={instance.name}
                files={[
                    { name: "Tree Farm Rusty's.mcworld", kind: "world" },
                    { name: "glazed_numbers_pbr.mcpack", kind: "pack" },
                ]}
                scope="They go into **shared data**, so 1.26.60.05-scenes and 1.26.52.3 get them too."
            />
        {/snippet}
        {#snippet header()}
            <InstanceHeader {instance} text={instanceHeaderEn} />
        {/snippet}
    </InstanceDetailScreen>
    </div>
    {#snippet statusbar()}
        <StatusBar
            text={en.shell.statusBar}
            version={ShellFixtures.launcherVersion}
            dataPath={ShellFixtures.dataPath}
            storeVersion={ShellFixtures.storeVersion}
        />
    {/snippet}
</AppFrame>

<style>
    .page {
        position: relative;
        display: flex;
        flex: 1 1 0;
        flex-direction: column;
        min-height: 0;
    }
</style>
