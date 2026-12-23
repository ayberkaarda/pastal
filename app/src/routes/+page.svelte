<script lang="ts">
  import { listenToAll } from '#lib/api/events.js';
  import { toFailure } from '#lib/api/errors.js';
  import BlockedScreen from '#lib/screens/BlockedScreen.svelte';
  import OrderScreen from '#lib/screens/OrderScreen.svelte';
  import StartScreen from '#lib/screens/StartScreen.svelte';
  import UnitScreen from '#lib/screens/UnitScreen.svelte';
  import { jobs } from '#lib/state/jobs.svelte.js';
  import { workspace } from '#lib/state/workspace.svelte.js';

  async function begin(): Promise<() => void> {
    const stop = await listenToAll({
      'file://hover': (over) => {
        workspace.hovered = over;
      },
      'file://dropped': (file) => {
        workspace.hovered = false;
        void workspace.importDropped(file.file_name);
      },
      'plan://progress': ({ tried }) => {
        jobs.planProgress(tried);
      },
      'plan://finished': (result) => void jobs.planFinished(result),
      'nesting://progress': ({ elapsed }) => {
        jobs.searchProgress(elapsed);
      },
      'nesting://improved': (preview) => {
        jobs.searchImproved(preview);
      },
      'nesting://finished': (result) => void jobs.searchFinished(result),
      'project://saved': (saved) => {
        workspace.saved = saved;
      }
    });
    await workspace.showStart();
    return stop;
  }

  $effect(() => {
    const started = begin();
    started.catch((reason: unknown) => {
      workspace.blocked = toFailure(reason);
      workspace.screen = 'blocked';
    });
    return () => {
      void started.then((stop) => {
        stop();
      });
    };
  });
</script>

{#if workspace.screen === 'blocked'}
  <BlockedScreen />
{:else if workspace.screen === 'start'}
  <StartScreen />
{:else if workspace.screen === 'unit' && workspace.pending}
  <UnitScreen question={workspace.pending.question} />
{:else if workspace.screen === 'order' && workspace.order}
  {#key workspace.order.id}<OrderScreen order={workspace.order} />{/key}
{/if}
