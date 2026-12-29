<script lang="ts">
    import InstanceRow from "./InstanceRow.svelte";
    import { InstanceListRules, type InstanceListProps } from "./InstanceList";

    let { instances, text, menuItems, label, onlaunch, onopen, onmenu, dropping = false, dropTarget }: InstanceListProps =
        $props();

    const ids = $derived(instances.map((instance) => instance.id));
    const emphasised = $derived((instances.find((instance) => instance.isDefault) ?? instances[0])?.id);
    const labelled = $derived(ids.find((id) => dropping && (dropTarget?.ids.includes(id) ?? false)));
</script>

<ul class="amml-instance-list" aria-label={label}>
    {#each instances as instance, index (instance.id)}
        {@const drop = InstanceListRules.drop(instance.id, dropping, dropTarget)}
        {@const edges = InstanceListRules.edges(ids, index, dropTarget)}
        <li
            data-instance={instance.id}
            class:amml-instance-list__target={drop === "target"}
            class:amml-instance-list__target--top={drop === "target" && edges.top}
            class:amml-instance-list__target--bottom={drop === "target" && edges.bottom}
        >
            <InstanceRow
                {instance}
                {text}
                {menuItems}
                emphasis={instance.id === emphasised}
                {onlaunch}
                {onopen}
                {onmenu}
                {drop}
                dropLabel={labelled === instance.id && dropTarget ? { title: dropTarget.title, detail: dropTarget.detail } : undefined}
            />
        </li>
    {/each}
</ul>

<style>
    .amml-instance-list {
        margin: 0;
        padding: 0;
        list-style: none;
        border-top: 1px solid var(--color-rad-line);
    }

    .amml-instance-list__target {
        box-shadow:
            inset 2px 0 0 var(--color-rad-brand-lift),
            inset -2px 0 0 var(--color-rad-brand-lift);
    }

    .amml-instance-list__target--top {
        border-top-left-radius: var(--radius-rad-card);
        border-top-right-radius: var(--radius-rad-card);
        box-shadow:
            inset 2px 0 0 var(--color-rad-brand-lift),
            inset -2px 0 0 var(--color-rad-brand-lift),
            inset 0 2px 0 var(--color-rad-brand-lift);
    }

    .amml-instance-list__target--bottom {
        border-bottom-left-radius: var(--radius-rad-card);
        border-bottom-right-radius: var(--radius-rad-card);
        box-shadow:
            inset 2px 0 0 var(--color-rad-brand-lift),
            inset -2px 0 0 var(--color-rad-brand-lift),
            inset 0 -2px 0 var(--color-rad-brand-lift);
    }

    .amml-instance-list__target--top.amml-instance-list__target--bottom {
        box-shadow: inset 0 0 0 2px var(--color-rad-brand-lift);
    }

    .amml-instance-list__target :global(.amml-instance-row) {
        border-radius: inherit;
    }
</style>
