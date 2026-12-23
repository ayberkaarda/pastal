<script lang="ts">
  import { commands } from '#lib/api/commands.js';
  import type { Room } from '#lib/bindings/Room.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import NumberField from '#lib/ui/NumberField.svelte';

  let { room }: { room: Room } = $props();

  function set(part: Partial<Room>) {
    return workspace.change(() => commands.setRoom({ ...(workspace.order?.room ?? room), ...part }));
  }
</script>

<div class="grid grid-cols-2 items-start gap-x-3 gap-y-2.5">
  <NumberField label={m.room_length()} value={room.max_length / 1000} unit="m" digits={2} commit={(value) => set({ max_length: value * 1000 })} />
  <NumberField label={m.room_plies()} value={room.max_plies} digits={0} commit={(max_plies) => set({ max_plies })} />
  <NumberField label={m.room_end_loss()} value={room.end_loss / 10} unit="cm" commit={(value) => set({ end_loss: value * 10 })} />
  <NumberField label={m.room_garments()} value={room.max_garments} digits={0} commit={(max_garments) => set({ max_garments })} />
  <NumberField label={m.room_over()} value={room.over} unit="%" commit={(over) => set({ over })} />
  <NumberField label={m.room_under()} value={room.under} unit="%" commit={(under) => set({ under })} />
  <div class="col-span-2">
    <NumberField
      label={m.room_lay_cost()}
      value={room.lay_cost / 1000}
      unit="m"
      hint={m.room_lay_cost_hint()}
      commit={(value) => set({ lay_cost: value * 1000 })}
    />
  </div>
</div>
