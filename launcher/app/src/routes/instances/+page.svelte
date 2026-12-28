<script lang="ts">
    import { goto } from "$app/navigation";
    import { ConfirmDialog, InstancesScreen } from "@amml/launcher-kit";
    import { getCurrentWebview } from "@tauri-apps/api/webview";
    import { getContext, onDestroy, onMount } from "svelte";
    import { LaunchEvents } from "#lib/api/LaunchEvents.ts";
    import { LauncherApi } from "#lib/api/LauncherApi.ts";
    import AppShell from "#lib/components/AppShell.svelte";
    import { FaultPresenter } from "#lib/present/FaultPresenter.ts";
    import { ExplorerImport } from "#lib/stores/ExplorerImport.ts";
    import { FaultActions } from "#lib/stores/FaultActions.ts";
    import { DragState } from "#lib/stores/DragState.ts";
    import { ImportStore } from "#lib/stores/ImportStore.svelte.ts";
    import { ImportTextSet } from "#lib/text/ImportTextSet.ts";
    import { InstancesStore } from "#lib/stores/InstancesStore.svelte.ts";
    import { ShellStore } from "#lib/stores/ShellStore.svelte.ts";

    const shell = getContext<ShellStore>(ShellStore.KEY);
    const explorer = getContext<ExplorerImport>(ExplorerImport);
    const store = new InstancesStore(LauncherApi, (path) => void goto(path), Date.now, (paths, target) =>
        explorer.open(paths, "drop", target),
    );

    // the instance row under a drag position; Tauri gives physical pixels of the window
    function rowAt(position: { x: number; y: number }): string | null {
        const ratio = window.devicePixelRatio || 1;
        const element = document.elementFromPoint(position.x / ratio, position.y / ratio);
        return element?.closest("[data-instance]")?.getAttribute("data-instance") ?? null;
    }
    const drag = new DragState();
    let dropping = $state(false);
    let stopDrops: (() => void) | undefined;
    let gone = false;
    const actions = new FaultActions(shell, LauncherApi, (path) => void goto(path), (text) => navigator.clipboard.writeText(text));
    // a launch the launcher refused comes first, the button's before the command line's; the cut-off install it
    // finished at start comes after
    const shown = $derived(store.fault ?? shell.launchFault ?? shell.startupFault);
    const fault = $derived(shown ? FaultPresenter.present(shown) : null);

    onMount(async () => {
        // listened for before the first read, so a launch between the two is not missed
        await store.watch(LaunchEvents);
        // the list is read first: the drag listener takes several calls and must not hold the rows back
        const loading = store.load();
        const unlisten = await getCurrentWebview().onDragDropEvent((event) => {
            const payload = event.payload;
            drag.apply(payload);
            dropping = drag.active && ImportStore.importable(drag.paths).length > 0;
            if (payload.type === "enter" || payload.type === "over") {
                if (dropping) store.dropOver(rowAt(payload.position));
            } else if (payload.type === "drop") {
                dropping = false;
                void store.drop(payload.paths, rowAt(payload.position));
            } else {
                store.dropLeave();
            }
        });
        // the page may be gone before the listener is ready
        if (gone) unlisten();
        else stopDrops = unlisten;
        await loading;
        await shell.loadStartupFault();
    });
    onDestroy(() => {
        gone = true;
        store.dispose();
        stopDrops?.();
    });
</script>

<AppShell
    {shell}
    {fault}
    onfault={() => {
        if (!shown) return;
        void actions.run(shown, () => store.load());
        if (shown === shell.launchFault) shell.dismissLaunchFault();
    }}
>
    <InstancesScreen
        instances={store.instances()}
        loaded={store.loaded}
        text={store.text}
        menuItems={store.menu}
        {dropping}
        dropText={ImportTextSet.dropZoneList()}
        dropTarget={store.dropTarget}
        dropChoose={ImportTextSet.dropOnList().choose}
        onnew={() => store.newInstance()}
        onreview={() => store.review()}
        onlaunch={(id) => {
            shell.dismissLaunchFault();
            void store.launch(id);
        }}
        onopen={(id) => store.open(id)}
        onmenu={(id, item) => store.menuAction(id, item)}
    />
    {#if store.pendingDelete}
        <ConfirmDialog
            open
            text={store.deleteText}
            values={{ name: store.pendingDelete.name }}
            path={store.pendingDelete.folder}
            confirmVariant="danger"
            onconfirm={() => store.confirmDelete()}
            oncancel={() => store.cancelDelete()}
        />
    {/if}
</AppShell>
