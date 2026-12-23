<script lang="ts">
  import { commands } from '#lib/api/commands.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import type { RulesView } from '#lib/bindings/RulesView.js';
  import { copies } from '#lib/i18n/decisionText.js';
  import { fixed, short } from '#lib/i18n/format.js';
  import type { PieceGroup } from '#lib/model/pieces.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import NumberField from '#lib/ui/NumberField.svelte';
  import PieceDrawing from '#lib/ui/PieceDrawing.svelte';
  import StatusIcon from '#lib/ui/StatusIcon.svelte';
  import { shapesOf } from './pieces';

  let { order, group }: { order: OrderView; group: PieceGroup } = $props();

  const panel = $props.id();
  let open = $state(false);

  const indices = $derived(group.members.map(({ index }) => index));
  const shapes = $derived(shapesOf(order, workspace.drawings, indices));
  const piece = $derived(group.base.piece);
  const included = $derived(group.members.some((member) => member.piece.included));
  const decided = $derived(group.members.some((member) => member.piece.answered.length > 0));
  /** All drawings of the row at one scale, so that the sizes can be compared. */
  const scale = $derived(
    Math.min(
      110 / Math.max(...group.members.map((member) => member.piece.width)),
      150 / Math.max(...group.members.map((member) => member.piece.length))
    )
  );

  const rules = $derived.by(() => {
    const { rules: own } = piece;
    const words = [own.any_quarter_turn ? m.rule_quarter() : m.rule_grain()];
    if (own.max_tilt > 0) words.push(m.rule_tilt({ angle: short(own.max_tilt) }));
    if (own.matched) words.push(m.rule_matched());
    if (own.accepts_flaws) words.push(m.rule_flaws());
    return words.join(', ');
  });

  function change(part: Partial<RulesView>) {
    return workspace.change(() => commands.setRules(indices, { ...piece.rules, ...part }));
  }

  async function tell(part: Partial<RulesView>): Promise<void> {
    workspace.failure = await change(part);
  }
</script>

<tbody class="border-b border-rule">
  <tr class={['h-[71px]', !included && 'text-ink-soft']}>
    <td class="py-0.5 pr-2.5"><PieceDrawing layers={shapes.toReversed()} /></td>
    <th scope="row" class="px-2.5 text-left text-[20px] font-extrabold break-words">{group.name}</th>
    <td class="px-2.5">{copies(piece)}</td>
    <td class="px-2.5 font-semibold whitespace-nowrap">
      {fixed(piece.length / 10, 1)} × {fixed(piece.width / 10, 1)}
    </td>
    <td class="px-2.5">
      <span class="flex items-center gap-2 text-note leading-5 font-bold">
        <StatusIcon status={included ? (decided ? 'decided' : 'good') : 'out'} />
        {included ? rules : m.piece_not_cut()}
      </span>
    </td>
    <td class="text-right">
      <button
        type="button"
        class="button button-short"
        aria-expanded={open}
        aria-controls={panel}
        aria-label="{group.name}: {open ? m.piece_close() : m.piece_open()}"
        onclick={() => {
          open = !open;
        }}>{open ? m.piece_close() : m.piece_open()}</button
      >
    </td>
  </tr>
  <tr id={panel} hidden={!open}>
    {#if open}
      <td colspan="6" class="pt-1 pb-5">
        <div class="rounded-card bg-cloth p-5">
          <ul class="flex flex-wrap items-end gap-x-6 gap-y-4">
            {#each group.members as member (member.index)}
              {const drawing = $derived(shapes.find(({ index }) => index === member.index))}
              <li class="flex flex-col items-center gap-1">
                {#if drawing}
                  <span class="block w-[158px]">
                    <PieceDrawing layers={[drawing]} width={158} height={116} {scale} stroke={2.4} />
                  </span>
                  <span class="font-extrabold" style:color={drawing.ink.line}>{drawing.size ?? m.no_size()}</span>
                {/if}
                <span class="text-note">
                  {fixed(member.piece.length / 10, 1)} × {fixed(member.piece.width / 10, 1)} cm
                </span>
              </li>
            {/each}
          </ul>
          <fieldset class="mt-5 grid grid-cols-2 gap-x-8 gap-y-1 border-t border-rule pt-3 max-sm:grid-cols-1">
            <legend class="sr-only">{m.piece_rules({ name: group.name })}</legend>
            <label class="option">
              <input
                type="checkbox"
                checked={included}
                onchange={(event) => {
                  const wanted = event.currentTarget.checked;
                  void workspace.changeOrTell(() => commands.setIncluded(indices, wanted));
                }}
              />{m.piece_included()}
            </label>
            <label class="option">
              <input
                type="checkbox"
                checked={piece.rules.any_quarter_turn}
                onchange={(event) => void tell({ any_quarter_turn: event.currentTarget.checked })}
              />{m.piece_quarter()}
            </label>
            <label class="option">
              <input
                type="checkbox"
                checked={piece.rules.matched}
                onchange={(event) => void tell({ matched: event.currentTarget.checked })}
              />{m.piece_matched()}
            </label>
            <label class="option">
              <input
                type="checkbox"
                checked={piece.rules.accepts_flaws}
                onchange={(event) => void tell({ accepts_flaws: event.currentTarget.checked })}
              />{m.piece_flaws()}
            </label>
            <div class="max-w-[240px] pt-2">
              <NumberField
                label={m.piece_tilt()}
                value={piece.rules.max_tilt}
                unit="°"
                digits={2}
                hint={m.piece_tilt_hint()}
                commit={(max_tilt) => change({ max_tilt })}
              />
            </div>
          </fieldset>
        </div>
      </td>
    {/if}
  </tr>
</tbody>
