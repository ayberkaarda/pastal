<script lang="ts">
  import type { NoteView } from '#lib/bindings/NoteView.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { decisionText, decisionTitle } from '#lib/i18n/decisionText.js';
  import { pieceName } from '#lib/i18n/errorText.js';
  import { notePlace, noteText, noteTitle, rejectText } from '#lib/i18n/noteText.js';
  import type { Decision } from '#lib/model/decisions.js';
  import { groupNotes } from '#lib/model/notes.js';
  import { groupPieces } from '#lib/model/pieces.js';
  import { m } from '#lib/paraglide/messages.js';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';

  interface Props {
    order: OrderView;
    decisions: readonly Decision[];
    reopen: (decision: Decision) => Promise<void>;
  }

  let { order, decisions, reopen }: Props = $props();

  const notes = $derived(groupNotes(order.notes));

  /** Patterns that are not cut, other than by an answer above. */
  const unused = $derived(
    groupPieces(order).filter(({ members }) =>
      members.every(
        ({ piece }) =>
          !piece.included && !piece.answered.some(({ answer }) => answer?.kind === 'leave_out')
      )
    )
  );

  function about(note: NoteView): string {
    const piece = note.piece === null ? undefined : order.pieces[note.piece];
    return piece ? pieceName(piece) : '';
  }
</script>

<ul class="mb-6">
  {#each decisions as decision (`${decision.key} ${decision.kind === 'unit' || decision.kind === 'layer' ? '' : decision.pieces.join()}`)}
    <li class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3.5 border-t border-rule py-3">
      <span class="grid grid-cols-[24px_minmax(0,1fr)] gap-x-2">
        <StatusIcon status="decided" />
        <span class="text-[19px] font-bold break-words">{decisionTitle(decision)}</span>
        <span class="col-start-2 text-note">{decisionText(decision)}</span>
      </span>
      <button
        type="button"
        class="button button-short"
        aria-label="{decisionTitle(decision)}: {m.change()}"
        onclick={() => void reopen(decision)}
      >
        {m.change()}
      </button>
    </li>
  {/each}
  {#each notes as [kind, entries] (kind)}
    <li class="grid grid-cols-[24px_minmax(0,1fr)] gap-x-2 border-t border-rule py-3">
      <StatusIcon status="good" />
      <span class="text-[19px] font-bold">
        {noteTitle(kind)}{entries.length > 1 ? ` (${entries.length})` : ''}
      </span>
      <div class="col-start-2 text-note">
        {#snippet entry(note: NoteView)}
          {about(note) ? `${about(note)}: ` : ''}{noteText(note)}
          <span class="whitespace-nowrap text-ink-soft">({notePlace(note)})</span>
        {/snippet}
        {#if entries.length === 1 && entries[0]}
          <p>{@render entry(entries[0])}</p>
        {:else}
          <details>
            <summary class="font-semibold">{m.list_notes()}</summary>
            <ul class="mt-1 list-disc pl-5">
              {#each entries as note, i (i)}<li>{@render entry(note)}</li>{/each}
            </ul>
          </details>
        {/if}
      </div>
    </li>
  {/each}
  {#each unused as group (group.key)}
    <li class="grid grid-cols-[24px_minmax(0,1fr)] gap-x-2 border-t border-rule py-3">
      <StatusIcon status="out" />
      <span class="text-[19px] font-bold break-words">{m.not_cut({ name: group.name })}</span>
      <span class="col-start-2 text-note">
        {group.material === null ? m.not_cut_text() : m.not_cut_material({ material: group.material })}
      </span>
    </li>
  {/each}
  {#each order.left_out as entry, i (i)}
    <li class="grid grid-cols-[24px_minmax(0,1fr)] gap-x-2 border-t border-rule py-3">
      <StatusIcon status="out" />
      <span class="text-[19px] font-bold break-words">{m.left_out({ block: entry.block })}</span>
      <span class="col-start-2 text-note">{rejectText(entry)}</span>
    </li>
  {/each}
  {#if decisions.length + notes.length + unused.length + order.left_out.length === 0}
    <li class="grid grid-cols-[24px_minmax(0,1fr)] gap-x-2 border-t border-rule py-3">
      <StatusIcon status="good" />
      <span class="text-[19px] font-bold">{m.reading_clean()}</span>
      <span class="col-start-2 text-note">{m.reading_clean_text()}</span>
    </li>
  {/if}
</ul>
