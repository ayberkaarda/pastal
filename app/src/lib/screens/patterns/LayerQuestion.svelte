<script lang="ts">
  import { untrack } from 'svelte';
  import { commands } from '#lib/api/commands.js';
  import type { LayerUseName } from '#lib/bindings/LayerUseName.js';
  import { layerUse } from '#lib/i18n/decisionText.js';
  import type { Decision, LayerDecision } from '#lib/model/decisions.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import QuestionLayout from './QuestionLayout.svelte';

  interface Props {
    decisions: readonly Decision[];
    reopen: (decision: Decision) => Promise<void>;
    done: () => void;
    decision: LayerDecision;
  }

  let { decisions, reopen, done, decision }: Props = $props();

  let use: LayerUseName | null = $state(untrack(() => decision.use));

  const OPTIONS = $derived([
    { use: 'marks', text: m.layer_marks_text() },
    { use: 'cutouts', text: m.layer_cutouts_text() },
    { use: 'ignore', text: m.layer_ignore_text() }
  ] as const);
</script>

<QuestionLayout
  {decisions}
  current={decision.key}
  reason={m.layer_reason()}
  title={m.layer_title({ name: decision.name })}
  intro={m.layer_intro({ count: decision.elements })}
  action={m.layer_confirm()}
  ready={use !== null}
  confirm={async () => {
    const chosen = use;
    if (chosen === null) return null;
    const failure = await workspace.change(() => commands.setLayer(decision.name, chosen));
    if (failure === null) done();
    return failure;
  }}
  {reopen}
>
  <fieldset class="grid grid-cols-3 gap-5 max-lg:grid-cols-1">
    <legend class="sr-only">{m.layer_legend()}</legend>
    {#each OPTIONS as option (option.use)}
      <label class="choice flex flex-col gap-3.5 p-[18px]">
        <svg aria-hidden="true" viewBox="0 0 400 230" class="block h-auto w-full max-lg:max-h-[160px]">
          <path
            d="M30 30H300L372 78 356 200H60Q34 130 30 30Z"
            fill="#CDD6DF"
            stroke="#15233B"
            stroke-width="4"
            stroke-linejoin="round"
          />
          {#if option.use === 'marks'}
            <path d="M120 96H250V160H120Z" fill="none" stroke="#15233B" stroke-width="3" stroke-dasharray="12 7" />
          {:else if option.use === 'cutouts'}
            <path d="M120 96H250V160H120Z" fill="#FCFDFD" stroke="#15233B" stroke-width="4" />
          {:else}
            <path d="M120 96H250V160H120Z" fill="none" stroke="#8296A6" stroke-width="2" stroke-dasharray="3 7" />
            <path d="M136 82L234 174M234 82L136 174" stroke="#15233B" stroke-width="4" />
          {/if}
        </svg>
        <span class="flex items-start gap-3.5">
          <input type="radio" name="layer" value={option.use} bind:group={use} />
          <span>
            <span class="block text-[21px] leading-[25px] font-extrabold">{layerUse(option.use)}</span>
            <span class="block text-note">{option.text}</span>
          </span>
        </span>
      </label>
    {/each}
  </fieldset>
  <span></span>
</QuestionLayout>
