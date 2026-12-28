<script lang="ts">
    import "@amml/launcher-kit/css/tokens.css";
    import "@amml/launcher-kit/css/base.css";
    import { afterNavigate, goto } from "$app/navigation";
    import { onDestroy, onMount, setContext, type Snippet } from "svelte";
    import { ImportEvents } from "#lib/api/ImportEvents.ts";
    import { JobEvents } from "#lib/api/JobEvents.ts";
    import { LaunchEvents } from "#lib/api/LaunchEvents.ts";
    import { LauncherApi } from "#lib/api/LauncherApi.ts";
    import ImportLayer from "#lib/components/ImportLayer.svelte";
    import { ExplorerImport } from "#lib/stores/ExplorerImport.ts";
    import { ImportLanding } from "#lib/stores/ImportLanding.ts";
    import { ImportStore } from "#lib/stores/ImportStore.svelte.ts";
    import { JobWatcher } from "#lib/stores/JobWatcher.ts";
    import { RegistryEvents } from "#lib/api/RegistryEvents.ts";
    import { I18n } from "#lib/i18n/index.ts";
    import { ShellStore } from "#lib/stores/ShellStore.svelte.ts";

    let { children }: { children: Snippet } = $props();

    const shell = new ShellStore(LauncherApi, RegistryEvents);
    setContext(ShellStore.KEY, shell);

    // files from Explorer and drops on the Instances list: "Choose where", then the review, over any page
    const importer = new ImportStore(
        LauncherApi,
        (path) => void goto(path),
        (id) => JobWatcher.untilEnded(id, LauncherApi, JobEvents),
        (tab, target) => void landing.land(target, tab),
    );
    setContext(ImportStore.KEY, importer);
    const explorer = new ExplorerImport(LauncherApi, importer, (path) => void goto(path));
    setContext(ExplorerImport, explorer);
    let stopImports: (() => void) | undefined;
    let stopLaunchFaults: (() => void) | undefined;

    const landing = new ImportLanding(LauncherApi, (path) => void goto(path));

    // The pack of the window's language. No pack means English, so a failure here changes nothing the player sees.
    onMount(async () => {
        try {
            I18n.adopt(await LauncherApi.i18nLoad(navigator.language));
        } catch {
            I18n.adopt(null);
        }
        // listened for before the first look, so a failure between the two is not missed
        stopLaunchFaults = await LaunchEvents.subscribe(() => void shell.loadLaunchFault());
        await shell.start();
        stopImports = await ImportEvents.subscribe(() => void explorer.check());
        await explorer.check();
    });

    afterNavigate((nav) => {
        void LauncherApi.usagePage(nav.to?.route.id ?? "", navigator.language).catch(() => {});
        void explorer.check();
    });

    onDestroy(() => {
        shell.dispose();
        stopImports?.();
        stopLaunchFaults?.();
    });
</script>

{@render children()}
<ImportLayer {importer} />
