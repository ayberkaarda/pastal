<script lang="ts">
  import { commands } from '#lib/api/commands.js';
  import { CommandFailure } from '#lib/api/errors.js';
  import type { Cloth } from '#lib/bindings/Cloth.js';
  import type { FlawArea } from '#lib/bindings/FlawArea.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { cm } from '#lib/i18n/format.js';
  import { piecesPerGarment } from '#lib/model/pieces.js';
  import { baseSize } from '#lib/model/sizes.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import { focusHeading } from '#lib/ui/focus.js';
  import Icon from '#lib/ui/Icon.svelte';
  import NumberField from '#lib/ui/NumberField.svelte';
  import SizeKey from '#lib/ui/SizeKey.svelte';
  import ClothPicture from './cloth/ClothPicture.svelte';
  import FlawList from './cloth/FlawList.svelte';

  let { order }: { order: OrderView } = $props();

  const FLAW = 50;
  let openedFlaw: number | null = $state(null);
  /** The repeats come back when the user tries another pattern and returns. */
  let lastRepeat = { x: 80, y: 70 };

  const cloth = $derived(order.cloth);
  const usable = $derived(cloth.width - 2 * cloth.selvedge);
  const base = $derived(baseSize(order.sizes));
  const tubular = $derived(cloth.form === 'tubular');
  const count = $derived(piecesPerGarment(order));

  type Pattern = 'plain' | 'lengthwise' | 'crosswise' | 'checks';
  const pattern: Pattern = $derived(
    cloth.repeat_x === null
      ? cloth.repeat_y === null
        ? 'plain'
        : 'lengthwise'
      : cloth.repeat_y === null
        ? 'crosswise'
        : 'checks'
  );
  const striped = $derived(pattern === 'lengthwise' || pattern === 'crosswise');

  type Change = (cloth: Cloth) => Partial<Cloth>;

  /** The change is worked out when its turn comes, so that quick edits do not undo each other. */
  function set(change: Change): Promise<CommandFailure | null> {
    return workspace.change(() => {
      const now = workspace.order?.cloth ?? cloth;
      return commands.setCloth({ ...now, ...change(now) });
    });
  }

  async function tell(change: Change): Promise<void> {
    workspace.failure = await set(change);
  }

  function choosePattern(next: Pattern): void {
    if (cloth.repeat_x !== null) lastRepeat.x = cloth.repeat_x;
    if (cloth.repeat_y !== null) lastRepeat.y = cloth.repeat_y;
    const { x, y } = lastRepeat;
    void tell(() => ({
      repeat_x: next === 'crosswise' || next === 'checks' ? x : null,
      repeat_y: next === 'lengthwise' || next === 'checks' ? y : null
    }));
  }

  /** The limits of the margin, seen from the width that is left between both. */
  async function setUsable(width: number): Promise<CommandFailure | null> {
    const failure = await set((now) => ({ selvedge: (now.width - width) / 2 }));
    if (failure?.details['field'] !== 'selvedge') return failure;
    const least = cloth.width - 2 * Number(failure.details['max']);
    const details = { field: 'width', min: String(least), max: String(cloth.width) };
    return new CommandFailure({ code: failure.code, message_key: '', details });
  }

  function addFlaw(x: number, y: number, open = false): void {
    const flaw: FlawArea = {
      x: Math.round(Math.max(0, x - FLAW / 2)),
      y: Math.round(Math.min(usable - FLAW, Math.max(0, y - FLAW / 2))),
      length: FLAW,
      width: FLAW
    };
    // Without a pointer, the place has to be typed.
    openedFlaw = open ? cloth.flaws.length : null;
    void tell(({ flaws }) => ({ flaws: [...flaws, flaw] }));
  }
</script>

<main class="flex flex-1 flex-col">
  <div class="flex items-end justify-between gap-6 px-8 pt-3 pb-2 max-lg:px-4">
    <div>
      <h1 {@attach focusHeading} class="text-title font-extrabold">{m.cloth_title()}</h1>
      <p class="font-medium text-ink-soft">
        {cloth.flaws.length > 0 ? m.cloth_intro_flaws() : m.cloth_intro()}
      </p>
    </div>
    {#if base}<SizeKey size={base} sizes={order.sizes} />{/if}
  </div>
  <div class="px-8 pb-3.5 max-lg:px-4">
    <ClothPicture {order} {cloth} mark={addFlaw} />
  </div>
  <div
    class="grid flex-1 grid-cols-[1.02fr_0.96fr_1.12fr_0.88fr_1.1fr_1.2fr] gap-[3px] bg-paper max-lg:grid-cols-2 max-sm:grid-cols-1"
  >
    <fieldset class="panel">
      <legend class="panel-title">{m.width_title()}</legend>
      <NumberField
        label={tubular ? m.width_tube() : m.width_full()}
        value={cloth.width / 10}
        unit="cm"
        commit={(value) => set(() => ({ width: value * 10 }))}
      />
      <NumberField label={m.width_usable()} value={usable / 10} unit="cm" commit={(value) => setUsable(value * 10)} />
      <p class="text-small">{m.width_note({ margin: cm(cloth.selvedge) })}</p>
    </fieldset>
    <fieldset class="panel">
      <legend class="panel-title">{m.nap_title()}</legend>
      {#each [['none', m.nap_none()], ['one_way', m.nap_one_way()], ['per_garment', m.nap_per_garment()]] as const as [nap, label] (nap)}
        <label class="option">
          <input type="radio" name="nap" checked={cloth.nap === nap} onchange={() => void tell(() => ({ nap }))} />{label}
        </label>
      {/each}
    </fieldset>
    <fieldset class="panel">
      <legend class="panel-title">{m.pattern_title()}</legend>
      <label class="option">
        <input type="radio" name="pattern" checked={pattern === 'plain'} onchange={() => { choosePattern('plain'); }} />
        {m.pattern_plain()}
      </label>
      <label class="option">
        <input type="radio" name="pattern" checked={striped} onchange={() => { choosePattern('lengthwise'); }} />
        {m.pattern_striped()}
      </label>
      {#if striped}
        <div class="flex gap-4 pl-9" role="radiogroup" aria-label={m.stripes_direction()}>
          {#each [['lengthwise', m.stripes_lengthwise()], ['crosswise', m.stripes_crosswise()]] as const as [way, label] (way)}
            <label class="option gap-2 text-note">
              <input type="radio" name="stripes" checked={pattern === way} onchange={() => { choosePattern(way); }} />{label}
            </label>
          {/each}
        </div>
      {/if}
      <label class="option">
        <input type="radio" name="pattern" checked={pattern === 'checks'} onchange={() => { choosePattern('checks'); }} />
        {m.pattern_checks()}
      </label>
      {#if pattern === 'plain'}
        <p class="text-small">{m.pattern_plain_note()}</p>
      {:else}
        <div class="flex gap-2">
          {#if cloth.repeat_x !== null}
            <NumberField label={m.repeat_x()} value={cloth.repeat_x / 10} unit="cm" commit={(value) => set(() => ({ repeat_x: value * 10 }))} />
          {/if}
          {#if cloth.repeat_y !== null}
            <NumberField label={m.repeat_y()} value={cloth.repeat_y / 10} unit="cm" commit={(value) => set(() => ({ repeat_y: value * 10 }))} />
          {/if}
        </div>
      {/if}
    </fieldset>
    <fieldset class="panel">
      <legend class="panel-title">{m.shrinkage_title()}</legend>
      <NumberField label={m.shrinkage_length()} value={cloth.shrinkage_length} unit="%" digits={2} commit={(shrinkage_length) => set(() => ({ shrinkage_length }))} />
      <NumberField label={m.shrinkage_width()} value={cloth.shrinkage_width} unit="%" digits={2} commit={(shrinkage_width) => set(() => ({ shrinkage_width }))} />
    </fieldset>
    <fieldset class="panel">
      <legend class="panel-title">{m.spreading_title()}</legend>
      {#each [['face_up', m.spreading_face_up()], ['face_to_face', m.spreading_face_to_face()]] as const as [spreading, label] (spreading)}
        <label class="option">
          <input
            type="radio"
            name="spreading"
            disabled={tubular}
            checked={(tubular ? 'face_to_face' : cloth.spreading) === spreading}
            onchange={() => void tell(() => ({ spreading }))}
          />{label}
        </label>
      {/each}
      <p class="text-small">
        {tubular
          ? m.spreading_tube_note()
          : cloth.spreading === 'face_up'
            ? m.spreading_face_up_note()
            : m.spreading_face_to_face_note()}
      </p>
      <div class="mt-1 flex flex-wrap gap-x-4 border-t border-rule pt-1" role="radiogroup" aria-label={m.form_title()}>
        {#each [['open_width', m.form_open()], ['tubular', m.form_tubular()]] as const as [form, label] (form)}
          <label class="option">
            <input type="radio" name="form" checked={cloth.form === form} onchange={() => void tell(() => ({ form }))} />{label}
          </label>
        {/each}
      </div>
    </fieldset>
    <div class="flex min-w-0 flex-col bg-table">
      <div class="px-5 pt-3 pb-3.5">
      <NumberField label={m.gap_field()} value={cloth.min_gap} unit="mm" digits={2} commit={(min_gap) => set(() => ({ min_gap }))} />
      </div>
      <div class={['flex-1 border-t border-rule px-5 pt-2.5 pb-3.5', cloth.flaws.length > 0 && 'bg-marker-pale']}>
        <FlawList
          flaws={cloth.flaws}
          opened={openedFlaw}
          open={(index) => {
            openedFlaw = index;
          }}
          add={() => {
            addFlaw(1000, usable / 2, true);
          }}
          save={(change) => set(({ flaws }) => ({ flaws: change(flaws) }))}
        />
      </div>
    </div>
  </div>
  <div class="flex items-center justify-between gap-6 bg-table-deep px-8 py-3 max-lg:px-4">
    <p>
      {m.cloth_summary({ count })}
      {cloth.nap === 'one_way' ? m.directions_one() : m.directions_two()}
    </p>
    <button
      type="button"
      class="button button-main"
      onclick={() => {
        workspace.step = 'plan';
      }}>{m.go_to_plan()}<Icon name="forward" /></button
    >
  </div>
</main>
