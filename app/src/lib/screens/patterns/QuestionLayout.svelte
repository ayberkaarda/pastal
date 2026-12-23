<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { CommandFailure } from '#lib/api/errors.js';
  import { decisionTitle } from '#lib/i18n/decisionText.js';
  import { errorText } from '#lib/i18n/errorText.js';
  import { windowAround, type Decision } from '#lib/model/decisions.js';
  import { m } from '#lib/paraglide/messages.js';
  import { focusHeading } from '#lib/ui/focus.js';
  import Icon from '#lib/ui/Icon.svelte';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';

  interface Props {
    /** All decisions; empty while the file is not read yet. */
    decisions: readonly Decision[];
    /** The key of the question on the screen. */
    current: string;
    /** Why the question is asked. */
    reason: string;
    title: string;
    intro: string;
    /** The drawing beside the question. Without it the question has the whole width. */
    picture?: Snippet;
    children: Snippet;
    action: string;
    ready?: boolean;
    confirm: () => Promise<CommandFailure | null>;
    reopen?: (decision: Decision) => Promise<void>;
    cancel?: (() => void) | null;
  }

  let {
    decisions,
    current,
    reason,
    title,
    intro,
    picture,
    children,
    action,
    ready = true,
    confirm,
    reopen,
    cancel = null
  }: Props = $props();

  const SHOWN = 4;
  let failure: CommandFailure | null = $state.raw(null);
  let busy = $state(false);

  const position = $derived(Math.max(0, decisions.findIndex((decision) => decision.key === current)));
  const previous = $derived(
    decisions.slice(0, position).findLast((decision) => !decision.open) ?? null
  );
  const steps = $derived(windowAround(decisions, position, SHOWN));

  async function submit(): Promise<void> {
    if (busy || !ready) return;
    busy = true;
    failure = await confirm();
    busy = false;
  }
</script>

{#snippet heading()}
  <div>
    <p class="text-lead font-bold text-ink-soft">
      {decisions.length > 0
        ? m.question_number({ number: position + 1, count: decisions.length })
        : m.question_first()}
      {reason}
    </p>
    <h1
      {@attach focusHeading}
      class="mt-1 font-condensed font-extrabold break-words {picture
        ? 'text-ask max-lg:text-[40px] max-lg:leading-[44px]'
        : 'text-question max-lg:text-[44px] max-lg:leading-[48px]'}"
    >
      {title}
    </h1>
    <p class="mt-2 max-w-[58em] text-[19px] leading-[26px]">{intro}</p>
  </div>
{/snippet}

<main class="flex flex-1 flex-col">
  <form
    class="flex flex-1 flex-col"
    onsubmit={(event) => {
      event.preventDefault();
      void submit();
    }}
  >
    {#if picture}
      <div
        class="grid flex-1 grid-cols-[minmax(0,1.28fr)_minmax(0,1fr)] items-center gap-9 px-8 py-6 max-lg:grid-cols-1 max-lg:px-4"
      >
        <div class="overflow-hidden rounded-card bg-cloth">{@render picture()}</div>
        <div class="flex flex-col gap-3.5">
          {@render heading()}
          {@render children()}
        </div>
      </div>
    {:else}
      <div class="flex flex-1 flex-col justify-between gap-6 px-8 pt-8 pb-6 max-lg:px-4">
        {@render heading()}
        {@render children()}
      </div>
    {/if}
    {#if failure}
      <p class="flex items-center gap-3 bg-violation-soft px-8 py-3 font-bold text-violation" role="alert">
        <StatusIcon status="broken" />{errorText(failure)}
      </p>
    {/if}
    <div class="flex items-center gap-6 bg-table px-8 py-3.5 max-lg:flex-wrap max-lg:gap-3 max-lg:px-4">
      {#if cancel}
        <button type="button" class="button" onclick={cancel}>
          <Icon name="back" />{m.cancel()}
        </button>
      {:else if previous && reopen}
        <button type="button" class="button" disabled={busy} onclick={() => void reopen(previous)}>
          <Icon name="back" />{m.question_back()}
        </button>
      {/if}
      <ol class="flex min-w-0 flex-1 gap-2.5 max-lg:order-3 max-lg:basis-full max-lg:flex-wrap" aria-label={m.decisions()}>
        {#each steps as step (`${step.key} ${step.open}`)}
          {const now = $derived(step.key === current)}
          {const number = $derived(decisions.indexOf(step) + 1)}
          <li
            class="flex min-h-[58px] max-w-[340px] min-w-0 flex-1 items-center gap-3 rounded-control px-3.5 py-2 max-lg:basis-48 {now
              ? 'border-3 border-ink bg-paper'
              : 'border-2 border-rule'}"
            aria-current={now ? 'step' : undefined}
          >
            <span
              class="flex size-[34px] flex-none items-center justify-center border-2 border-ink font-condensed text-[24px] font-extrabold {now
                ? 'bg-marker'
                : step.open
                  ? 'bg-paper'
                  : 'bg-ink text-white'}"
            >
              {#if step.open || now}{number}{:else}<Icon name="check" size={20} />{/if}
            </span>
            <span class="min-w-0">
              <span class="block truncate leading-[21px] font-extrabold">{decisionTitle(step)}</span>
              <span class="block text-small leading-[19px]">
                {now ? m.step_now() : step.open ? m.step_later() : m.step_answered()}
              </span>
            </span>
          </li>
        {/each}
      </ol>
      <button type="submit" class="button button-main max-lg:ml-auto" disabled={!ready || busy}>
        {action}<Icon name="forward" />
      </button>
    </div>
  </form>
</main>
