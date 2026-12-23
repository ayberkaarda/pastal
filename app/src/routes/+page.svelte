<script lang="ts">
  import { m } from '#lib/paraglide/messages.js';
</script>

<div class="flex min-h-screen flex-col">
  <header class="flex items-center justify-between bg-table px-8 py-4">
    <h1 class="text-[40px] leading-[42px] font-extrabold">PASTAL</h1>
    <p class="font-semibold">{m.local_files_note()}</p>
  </header>
  <main class="px-8 py-6">
    <h2 class="border-b-3 border-ink pb-2 text-[23px] leading-7 font-extrabold">
      {m.orders_heading()}
    </h2>
    <p class="py-6">{m.orders_empty()}</p>
  </main>
</div>
