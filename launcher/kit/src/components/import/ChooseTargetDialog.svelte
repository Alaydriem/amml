<script lang="ts">
    import { Template } from "../../text/Template";
    import Button from "../primitives/Button.svelte";
    import Callout from "../primitives/Callout.svelte";
    import Dialog from "../primitives/Dialog.svelte";
    import Eyebrow from "../primitives/Eyebrow.svelte";
    import RichText from "../primitives/RichText.svelte";
    import type { ChooseTargetDialogProps } from "./ChooseTargetDialog";

    let { open = false, inline = false, files, targets, value, text, onchange, onnext, oncancel }: ChooseTargetDialogProps = $props();

    const groupId = $props.id();
</script>

<Dialog
    {open}
    {inline}
    size="xl"
    eyebrow={Template.fill(text.eyebrow, { count: files.length })}
    eyebrowTone="faint"
    title={text.title}
    onclose={() => oncancel?.()}
>
    <span class="amml-choose__files">{files.join(" · ")}</span>
    <div class="amml-choose__targets" role="radiogroup" aria-labelledby={groupId}>
        <Eyebrow size="sm" id={groupId}>{text.folderLabel}</Eyebrow>
        {#each targets as target (target.id)}
            <button
                type="button"
                role="radio"
                aria-checked={target.id === value}
                class="amml-choose__target"
                class:amml-choose__target--on={target.id === value}
                onclick={() => onchange?.(target.id)}
            >
                <span class="amml-choose__radio" aria-hidden="true"></span>
                <span class="amml-choose__body">
                    <span class="amml-choose__head">
                        <span class="amml-choose__label">{target.label}</span>
                        {#if !target.shared}
                            <span class="amml-choose__tag">{text.ownTag}</span>
                        {/if}
                    </span>
                    {#if target.shared && target.instances.length > 0}
                        <span class="amml-choose__instances">
                            {#each target.instances as name, index (name)}
                                {index > 0 ? ", " : ""}{name}{#if target.running.includes(name)}{" "}<span class="amml-choose__running">{text.running}</span>{/if}
                            {/each}
                        </span>
                    {/if}
                    <span class="amml-choose__folder">{target.folder}</span>
                </span>
            </button>
        {/each}
    </div>
    <Callout ground="base"><RichText parts={Template.parts(text.note, {})} /></Callout>
    {#snippet actions()}
        <Button variant="ghost" onclick={() => oncancel?.()}>{#snippet children()}{text.cancel}{/snippet}</Button>
        <Button variant="primary" disabled={value === null} onclick={() => onnext?.()}>{#snippet children()}{text.next}{/snippet}</Button>
    {/snippet}
</Dialog>

<style>
    .amml-choose__files {
        color: var(--color-rad-faint);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-mono);
        line-height: 18px;
        overflow-wrap: anywhere;
    }

    .amml-choose__targets {
        display: flex;
        flex-direction: column;
        gap: 6px;
    }

    .amml-choose__target {
        display: flex;
        align-items: flex-start;
        gap: 12px;
        width: 100%;
        padding: 12px;
        border: 1px solid transparent;
        border-radius: var(--radius-rad-md);
        background: var(--color-rad-void);
        color: inherit;
        text-align: left;
        cursor: pointer;
    }

    .amml-choose__target--on {
        border-color: var(--color-rad-brand-edge);
        background: var(--color-rad-brand-wash);
    }

    .amml-choose__target:focus-visible {
        outline: 2px solid var(--color-rad-brand-lift);
        outline-offset: 2px;
    }

    .amml-choose__radio {
        flex-shrink: 0;
        box-sizing: border-box;
        width: 16px;
        height: 16px;
        margin-top: 2px;
        border: 1.5px solid var(--color-rad-line-2);
        border-radius: var(--radius-rad-pill);
    }

    .amml-choose__target--on .amml-choose__radio {
        border: 5px solid var(--color-rad-brand-lift);
        background: var(--color-rad-tx);
    }

    .amml-choose__body {
        display: flex;
        flex: 1 1 0;
        flex-direction: column;
        gap: 4px;
        min-width: 0;
    }

    .amml-choose__head {
        display: flex;
        align-items: center;
        gap: 10px;
    }

    .amml-choose__label {
        flex: 1 1 0;
        color: var(--color-rad-tx);
        font-size: var(--text-rad-body-sm);
        font-weight: var(--font-weight-rad-strong);
        line-height: 18px;
    }

    .amml-choose__tag {
        color: var(--color-rad-faint);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-caption);
        letter-spacing: var(--tracking-rad-tag);
        line-height: 14px;
        text-transform: uppercase;
    }

    .amml-choose__instances {
        color: var(--color-rad-dim);
        font-size: var(--text-rad-small);
        line-height: 18px;
    }

    .amml-choose__running {
        color: var(--color-rad-warn);
    }

    .amml-choose__folder {
        color: var(--color-rad-faint);
        font-family: var(--font-rad-mono);
        font-size: var(--text-rad-label);
        line-height: 16px;
        overflow-wrap: anywhere;
    }
</style>
