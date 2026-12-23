<script lang="ts">
  import type { UnitQuestionView } from '#lib/bindings/UnitQuestionView.js';
  import { workspace } from '#lib/state/workspace.svelte.js';
  import Notices from '#lib/ui/Notices.svelte';
  import OrderHeader from '#lib/ui/OrderHeader.svelte';
  import UnitQuestion from './patterns/UnitQuestion.svelte';

  let { question }: { question: UnitQuestionView } = $props();
</script>

<!-- The file cannot be read before its unit is known. -->
<div class="flex min-h-screen flex-col">
  <OrderHeader />
  <Notices />
  <UnitQuestion
    decisions={[]}
    choices={question.choices}
    chosen={null}
    block={question.block}
    outline={null}
    doubt={question.doubt}
    confirm={async (unit) => {
      await workspace.confirmUnit(unit);
      return null;
    }}
    cancel={() => void workspace.leave()}
  />
</div>
