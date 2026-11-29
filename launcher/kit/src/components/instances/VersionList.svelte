<script lang="ts">
    import { RovingFocus } from "../primitives/RovingFocus";
    import Skeleton from "../primitives/Skeleton.svelte";
    import VersionRow from "./VersionRow.svelte";
    import { VersionListRules, type VersionListProps } from "./VersionList";

    let { versions, text, label, value, onchange, loading = false }: VersionListProps = $props();

    const placeholders = [1, 2, 3, 4, 5];

    let group: HTMLElement | undefined = $state();

    const selected = $derived(versions.findIndex((version) => version.version === value));
    const stop = $derived(VersionListRules.stop(versions, selected));

    function onkeydown(event: KeyboardEvent, index: number) {
        const target = RovingFocus.target(event.key, index, versions.length, {
            axis: "vertical",
            disabled: (at) => VersionListRules.disabled(versions[at]),
        });
        if (target === null) return;
        event.preventDefault();
        const version = versions[target];
        if (version) onchange?.(version.version);
        group?.querySelectorAll<HTMLElement>('[role="radio"]')[target]?.focus();
    }
</script>

<div bind:this={group} class="amml-version-list" role="radiogroup" aria-label={label} aria-busy={loading}>
    {#if loading}
        {#each placeholders as placeholder (placeholder)}
            <div class="amml-version-list__loading" aria-hidden="true">
                <Skeleton width="18px" height={18} tone="soft" radius="xs" />
                <span class="amml-version-list__loading-text">
                    <Skeleton width="30%" height={14} />
                </span>
                <span class="amml-version-list__loading-state">
                    <Skeleton width="84px" height={18} tone="soft" radius="seg" />
                </span>
            </div>
        {/each}
    {:else}
        {#each versions as version, index (version.version)}
            <VersionRow
                {version}
                {text}
                selected={index === selected}
                stop={index === stop}
                onselect={(next) => onchange?.(next)}
                onkeydown={(event) => onkeydown(event, index)}
            />
        {/each}
    {/if}
</div>

<style>
    .amml-version-list {
        display: flex;
        flex-direction: column;
        border-top: 1px solid var(--color-rad-line);
    }

    .amml-version-list__loading {
        display: flex;
        align-items: center;
        gap: 16px;
        height: 49px;
        padding: 0 14px;
        border-bottom: 1px solid var(--color-rad-line);
    }

    .amml-version-list__loading-text {
        display: flex;
        flex: 1;
        min-width: 0;
    }

    .amml-version-list__loading-state {
        display: flex;
        flex-shrink: 0;
        justify-content: flex-end;
        width: 170px;
    }
</style>
