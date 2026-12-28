<script lang="ts">
    import { goto } from "$app/navigation";
    import {
        Button,
        Callout,
        ExportNotice,
        ConfirmDialog,
        DropZone,
        ImportReviewDialog,
        InstanceDetailScreen,
        InstanceHeader,
        type DropFile,
    } from "@amml/launcher-kit";
    import { getCurrentWebview } from "@tauri-apps/api/webview";
    import { getContext, onMount, untrack } from "svelte";
    import { JobEvents } from "#lib/api/JobEvents.ts";
    import { LauncherApi } from "#lib/api/LauncherApi.ts";
    import { FaultPresenter } from "#lib/present/FaultPresenter.ts";
    import { ImportPresenter } from "#lib/present/ImportPresenter.ts";
    import { FaultActions } from "#lib/stores/FaultActions.ts";
    import { DragState } from "#lib/stores/DragState.ts";
    import { ExportStore } from "#lib/stores/ExportStore.svelte.ts";
    import { ImportStore } from "#lib/stores/ImportStore.svelte.ts";
    import { InstanceDetailStore } from "#lib/stores/InstanceDetailStore.svelte.ts";
    import { JobWatcher } from "#lib/stores/JobWatcher.ts";
    import { ShellStore } from "#lib/stores/ShellStore.svelte.ts";
    import { ImportTextSet } from "#lib/text/ImportTextSet.ts";
    import AppShell from "./AppShell.svelte";

    let { name, landTab = null, landAt = null }: { name: string; landTab?: string | null; landAt?: string | null } = $props();

    const shell = getContext<ShellStore>(ShellStore.KEY);
    const store = new InstanceDetailStore(
        untrack(() => name),
        LauncherApi,
        (path) => void goto(path),
        () => shell.registries,
    );
    const here = `/instances/${encodeURIComponent(untrack(() => name))}`;
    const importer = new ImportStore(
        LauncherApi,
        (path) => void goto(path),
        (id) => JobWatcher.untilEnded(id, LauncherApi, JobEvents),
        (tab) => void store.imported(tab),
        () => here,
    );
    const exporter = new ExportStore(
        LauncherApi,
        (path) => void goto(path),
        (id) => JobWatcher.untilEnded(id, LauncherApi, JobEvents),
        () => `${here}?tab=${store.tab}&at=${Date.now()}`,
    );
    const actions = new FaultActions(shell, LauncherApi, (path) => void goto(path), (text) => navigator.clipboard.writeText(text));
    const fault = $derived(importer.fault ?? exporter.fault ?? store.fault);
    const shownFault = $derived(fault ? FaultPresenter.present(fault) : null);
    const shown = $derived(store.header());
    const managerWarning = $derived(store.managerWarning());
    const reviewText = $derived(ImportTextSet.review());
    const review = $derived(importer.review ? ImportPresenter.review(importer.review, ImportTextSet.sharedLabel()) : null);
    const drag = new DragState();
    let dragging = $state(false);
    let dragged = $state<DropFile[]>([]);

    async function rowMenu(itemId: string, folder: string | undefined) {
        if (folder === undefined || store.instance === null) return;
        if (itemId === "export") await exporter.export(store.instance.name, folder);
        else if (itemId === "folder") await store.showFolder(folder);
    }

    async function importFiles(paths: string[]) {
        if (store.targetId() === null) await store.loadData();
        const target = store.targetId();
        if (target !== null) await importer.open(paths, target);
    }

    async function pick() {
        const paths = await LauncherApi.importPickFiles();
        await importFiles(paths);
    }

    // an import from Explorer or the list lands here with the tab of what it wrote
    $effect(() => {
        const at = landAt;
        const tab = landTab;
        if (at !== null && (tab === "worlds" || tab === "packs")) void untrack(() => store.imported(tab));
    });

    onMount(() => {
        void store.load();
        let stop: (() => void) | undefined;
        let gone = false;
        void getCurrentWebview()
            .onDragDropEvent((event) => {
                const payload = event.payload;
                drag.apply(payload);
                dragging = drag.active;
                if (payload.type === "enter") dragged = ImportPresenter.dropFiles(payload.paths);
                else if (payload.type === "drop") void importFiles(payload.paths);
            })
            .then((unlisten) => {
                if (gone) unlisten();
                else stop = unlisten;
            });
        return () => {
            gone = true;
            stop?.();
            // a review that waits on a running game stops polling when the page goes
            importer.cancel();
        };
    });
</script>

{#snippet oldManager()}
    <Callout tone="warn">
        <span>{managerWarning?.text}</span>
        <Button variant="secondary" onclick={() => store.updateManager()}>
            {#snippet children()}{managerWarning?.action}{/snippet}
        </Button>
    </Callout>
{/snippet}

<AppShell
    {shell}
    fault={shownFault}
    onfault={() => {
        if (importer.fault) importer.cancel();
        else if (exporter.fault) exporter.dismiss();
        else if (fault) actions.run(fault, () => store.load());
    }}
>
    {#if shown}
        <div class="detail-page">
            <InstanceDetailScreen
                mods={store.installed()}
                text={store.text}
                tab={store.tab}
                worlds={store.worldModels()}
                packs={store.packModels()}
                where={store.where()}
                onupdateall={() => store.updateAll()}
                onadd={() => store.add()}
                ontoggle={(id, enabled) => store.toggle(id, enabled)}
                onmenu={(id, item) => store.menuAction(id, item)}
                onupdate={(id) => store.update(id)}
                ontab={(tab) => store.setTab(tab)}
                onopenfolder={(tab) => store.openDataFolder(tab)}
                onimport={() => pick()}
                onworldmenu={(id, itemId) => {
                    const world = store.world(id);
                    void rowMenu(itemId, world?.folder);
                }}
                onpackmenu={(id, itemId) => void rowMenu(itemId, id)}
                query={store.query}
                onsearch={(query) => (store.query = query)}
                notice={managerWarning ? oldManager : undefined}
            >
                {#snippet overlay()}
                    <DropZone
                        active={dragging}
                        text={ImportTextSet.dropZone()}
                        target={store.instance?.name}
                        files={dragged}
                        scope={store.dropScope()}
                    />
                {/snippet}
                {#snippet header()}
                    <InstanceHeader
                        instance={shown}
                        text={store.headerText}
                        onback={() => store.back()}
                        ondelete={() => store.askDelete()}
                        onopenfolder={() => store.openFolder()}
                        onlaunch={() => store.launch()}
                        menuItems={store.headerMenu}
                        onmenu={(_, item) => store.headerAction(item)}
                    />
                {/snippet}
            </InstanceDetailScreen>
        </div>
    {/if}
    {#if importer.notice}
        <div class="import-notice" role="status"><Callout tone="ok">{importer.notice}</Callout></div>
    {:else if exporter.notice}
        <div class="import-notice">
            <ExportNotice
                text={ImportTextSet.exportNotice()}
                file={exporter.notice.file}
                folder={exporter.notice.folder}
                onshow={() => exporter.showFolder()}
            />
        </div>
    {/if}
    {#if importer.step === "review" && review}
        <ImportReviewDialog
            open
            {review}
            text={reviewText}
            back={importer.fromChoose}
            onconfirm={() => importer.confirm()}
            oncancel={() => importer.cancel()}
            onback={() => importer.back()}
        />
    {/if}
    {#if store.pendingRemove}
        <ConfirmDialog
            open
            text={store.removeText}
            values={{ title: store.pendingRemove.title ?? store.pendingRemove.id, id: store.pendingRemove.id }}
            confirmVariant="danger"
            onconfirm={() => store.confirmRemove()}
            oncancel={() => store.cancelRemove()}
        />
    {/if}
    {#if store.pendingDelete && store.instance}
        <ConfirmDialog
            open
            text={store.deleteText}
            values={{ name: store.instance.name }}
            path={store.instance.folder}
            confirmVariant="danger"
            onconfirm={() => store.confirmDelete()}
            oncancel={() => store.cancelDelete()}
        />
    {/if}
</AppShell>

<style>
    .import-notice {
        position: fixed;
        right: 40px;
        bottom: 84px;
        z-index: 50;
    }

    .detail-page {
        position: relative;
        display: flex;
        flex: 1 1 0;
        flex-direction: column;
        min-height: 0;
    }
</style>
