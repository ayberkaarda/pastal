<script lang="ts">
  import type { CommandFailure } from '#lib/api/errors.js';
  import type { OrderView } from '#lib/bindings/OrderView.js';
  import { requestFor, type OfferedMarker } from '#lib/i18n/output.js';
  import type { PlotterSettings } from '#lib/model/plotter.js';
  import { m } from '#lib/paraglide/messages.js';
  import { output } from '#lib/state/output.svelte.js';
  import NumberField from '#lib/ui/NumberField.svelte';

  let { order, marker }: { order: OrderView; marker: OfferedMarker } = $props();

  const settings = $derived(output.plotter);
  const id = $props.id();

  const PENS = [1, 2, 3, 4, 5, 6, 7, 8];
  /** Where a value starts when it is switched on. */
  const [SPEED, FRAME] = [30, 1000];

  /** Settings are remembered once a file could be made with them. */
  async function change(part: Partial<PlotterSettings>): Promise<CommandFailure | null> {
    const next = { ...output.plotter, ...part };
    const failure = await output.prepare(
      requestFor(order, marker, 'plotter', next),
      requestFor(order, marker, 'plotter', output.plotter)
    );
    if (failure === null) output.remember(next);
    return failure;
  }
</script>

<section class="flex flex-col gap-2.5" aria-labelledby="{id}-title">
  <div class="flex items-baseline justify-between gap-2">
    <h2 id="{id}-title" class="text-section font-extrabold">{m.plotter_settings()}</h2>
    <span class="text-small">{m.plotter_remembered()}</span>
  </div>
  <div class="grid grid-cols-2 gap-3">
    <label class="flex flex-col gap-1 text-note leading-[21px] font-semibold">
      {m.plotter_pen()}
      <span class="field">
        <select
          value={settings.pen}
          onchange={(event) => {
            output.remember({ ...settings, pen: Number(event.currentTarget.value) });
          }}
        >
          {#each PENS as number (number)}
            <option value={number}>{m.plotter_pen_number({ number })}</option>
          {/each}
        </select>
      </span>
    </label>
    <label class="flex flex-col gap-1 text-note leading-[21px] font-semibold">
      {m.plotter_origin()}
      <span class="field">
        <select
          value={settings.origin}
          onchange={(event) => {
            const origin = event.currentTarget.value === 'middle' ? 'middle' : 'corner';
            output.remember({ ...settings, origin });
          }}
        >
          <option value="corner">{m.plotter_corner()}</option>
          <option value="middle">{m.plotter_middle()}</option>
        </select>
      </span>
    </label>
  </div>
  <div>
    <label class="option">
      <input
        type="checkbox"
        checked={settings.speed !== null}
        onchange={(event) => {
          output.remember({ ...settings, speed: event.currentTarget.checked ? SPEED : null });
        }}
      />{m.plotter_speed_set()}
    </label>
    {#if settings.speed !== null}
      <NumberField
        label={m.plotter_speed()}
        value={settings.speed}
        unit={m.plotter_speed_unit()}
        digits={0}
        inline
        commit={(speed) => change({ speed })}
      />
    {:else}
      <p class="pl-9 text-small">{m.plotter_speed_own()}</p>
    {/if}
  </div>
  <div>
    <label class="option">
      <input
        type="checkbox"
        checked={settings.frame !== null}
        onchange={(event) => {
          output.remember({ ...settings, frame: event.currentTarget.checked ? FRAME : null });
        }}
      />{m.plotter_frame_set()}
    </label>
    {#if settings.frame !== null}
      <NumberField
        label={m.plotter_frame()}
        value={settings.frame / 10}
        unit="cm"
        inline
        commit={(frame) => change({ frame: frame * 10 })}
      />
    {/if}
  </div>
</section>
