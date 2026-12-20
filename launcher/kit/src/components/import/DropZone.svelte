<script lang="ts">
    import Icon from "../primitives/Icon.svelte";
    import RichText from "../primitives/RichText.svelte";
    import { Template } from "../../text/Template";
    import { DropZoneRules, type DropZoneProps } from "./DropZone";

    let { active, text, target, files = [], scope }: DropZoneProps = $props();

    const detailed = $derived(DropZoneRules.detailed({ target, files }));
</script>

{#if active}
    <div class="amml-drop-zone" class:amml-drop-zone--detailed={detailed} role="status">
        {#if detailed}
            <div class="amml-drop-zone__card">
                <div class="amml-drop-zone__head">
                    <span class="amml-drop-zone__eyebrow">{DropZoneRules.release(text, files.length)}</span>
                    <span class="amml-drop-zone__target">{Template.fill(text.into ?? "{target}", { target: target ?? "" })}</span>
                </div>
                <ul class="amml-drop-zone__files">
                    {#each files as file, index (index)}
                        <li class="amml-drop-zone__file">
                            <span class="amml-drop-zone__kind amml-drop-zone__kind--{file.kind}">{text.kinds?.[file.kind] ?? file.kind}</span>
                            <span class="amml-drop-zone__name">{file.name}</span>
                            <span class="amml-drop-zone__tab">{text.tabs?.[file.kind] ?? ""}</span>
                        </li>
                    {/each}
                </ul>
                {#if scope}
                    <p class="amml-drop-zone__line"><Icon name="layers" size={16} /><span><RichText parts={Template.parts(scope)} /></span></p>
                {/if}
                {#if text.nothingYet}
                    <p class="amml-drop-zone__line amml-drop-zone__line--faint"><Icon name="eye" size={16} /><span>{text.nothingYet}</span></p>
                {/if}
            </div>
        {:else}
            <Icon name="download" size={24} />
            <span class="amml-drop-zone__title">{text.title}</span>
            <span class="amml-drop-zone__hint">{text.hint}</span>
        {/if}
    </div>
{/if}

<style>
    .amml-drop-zone {
        position: absolute;
        inset: 0;
        z-index: 10;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 10px;
        border: 1.5px dashed var(--color-rad-brand-edge);
        border-radius: var(--radius-rad-lg);
        background: color-mix(in oklab, var(--color-rad-void) 82%, transparent);
        color: var(--color-rad-brand-lift);
        pointer-events: none;
    }

    .amml-drop-zone--detailed {
        border: 2px dashed var(--color-rad-brand-lift);
        background: color-mix(in oklab, var(--color-rad-void) 92%, var(--color-rad-brand));
    }

    .amml-drop-zone__title {
        color: var(--color-rad-tx);
        font-size: var(--text-rad-title-sm);
        font-weight: var(--font-weight-rad-strong);
        line-height: 24px;
    }

    .amml-drop-zone__hint {
        color: var(--color-rad-dim);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-mono);
        line-height: 16px;
    }

    .amml-drop-zone__card {
        display: flex;
        flex-direction: column;
        gap: 18px;
        width: min(520px, 90%);
    }

    .amml-drop-zone__head {
        display: flex;
        flex-direction: column;
        gap: 6px;
    }

    .amml-drop-zone__eyebrow {
        color: var(--color-rad-brand-lift);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-label);
        letter-spacing: var(--tracking-rad-label);
        line-height: 16px;
        text-transform: uppercase;
    }

    .amml-drop-zone__target {
        color: var(--color-rad-tx);
        font-size: var(--text-rad-title-lg);
        font-weight: var(--font-weight-rad-strong);
        letter-spacing: var(--tracking-rad-heading);
        line-height: 36px;
    }

    .amml-drop-zone__files {
        display: flex;
        flex-direction: column;
        margin: 0;
        padding: 0;
        border-radius: var(--radius-rad-md);
        background: var(--color-rad-sheet);
        box-shadow: inset 0 0 0 1px var(--color-rad-line);
        list-style: none;
    }

    .amml-drop-zone__file {
        display: flex;
        align-items: center;
        gap: 14px;
        padding: 12px 16px;
    }

    .amml-drop-zone__file + .amml-drop-zone__file {
        border-top: 1px solid var(--color-rad-line);
    }

    .amml-drop-zone__kind {
        flex-shrink: 0;
        width: 86px;
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-label);
        letter-spacing: var(--tracking-rad-tag);
        line-height: 16px;
        text-transform: uppercase;
    }

    .amml-drop-zone__kind--world {
        color: var(--color-rad-ok);
    }

    .amml-drop-zone__kind--pack,
    .amml-drop-zone__kind--addon {
        color: var(--color-rad-brand-lift);
    }

    .amml-drop-zone__name {
        flex: 1 1 0;
        min-width: 0;
        overflow: hidden;
        color: var(--color-rad-tx);
        font-size: var(--text-rad-body-sm);
        line-height: 20px;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .amml-drop-zone__tab {
        flex-shrink: 0;
        color: var(--color-rad-faint);
        font-size: var(--text-rad-small);
        line-height: 18px;
    }

    .amml-drop-zone__line {
        display: flex;
        align-items: flex-start;
        gap: 10px;
        margin: 0;
        color: var(--color-rad-dim);
        font-size: var(--text-rad-body-sm);
        line-height: 20px;
    }

    .amml-drop-zone__line :global(svg) {
        flex-shrink: 0;
        margin-top: 2px;
        color: var(--color-rad-brand-lift);
    }

    .amml-drop-zone__line--faint {
        color: var(--color-rad-faint);
    }

    .amml-drop-zone__line--faint :global(svg) {
        color: var(--color-rad-faint);
    }
</style>
