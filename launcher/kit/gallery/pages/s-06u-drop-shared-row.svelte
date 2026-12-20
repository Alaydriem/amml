<script module lang="ts">
    import type { GalleryMeta } from "../Gallery";
    export const meta: GalleryMeta = { title: "06u Drop on Instances / over a shared-data row", group: "Screens", order: 6.22, frame: true };
</script>

<script lang="ts">
    import { ShellFixtures } from "../../src/fixtures/shell";
    import { en } from "../../src/text/en";
    import { AppFrame, StatusBar, TitleBar } from "../../src/components/shell";
    import InstancesScreen from "../../src/screens/InstancesScreen.svelte";
    import { InstanceFixtures } from "../../src/fixtures/instances";
    import { instanceMenuEn, instancesEn } from "../../src/text/en/instances";
    import { dropOnListEn, dropZoneListEn } from "../../src/text/en/importReview";

    let instances = $state(InstanceFixtures.instances);

    function launch(id: string) {
        instances = instances.map((instance) =>
            instance.id === id ? { ...instance, running: true, activity: "running since now" } : instance,
        );
    }
</script>

<AppFrame>
    {#snippet titlebar()}
        <TitleBar
            text={en.shell.titleBar}
            registryFetched={ShellFixtures.registryFetched}
        />
    {/snippet}
    <InstancesScreen
        {instances}
        text={instancesEn}
        menuItems={instanceMenuEn}
        dropping
        dropText={dropZoneListEn}
        dropChoose={dropOnListEn.choose}
        dropTarget={{ ids: [InstanceFixtures.instances[0]!.id, InstanceFixtures.instances[1]!.id], ...{ title: dropOnListEn.shared, detail: dropOnListEn.sharedDetail } }}
        onlaunch={launch}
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
