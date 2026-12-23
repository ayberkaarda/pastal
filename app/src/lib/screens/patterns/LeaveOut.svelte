<script lang="ts">
  import { commands } from '#lib/api/commands.js';
  import type { QuestionKind } from '#lib/bindings/QuestionKind.js';
  import { m } from '#lib/paraglide/messages.js';
  import { workspace } from '#lib/state/workspace.svelte.js';

  interface Props {
    pieces: readonly number[];
    question: QuestionKind;
    done: () => void;
  }

  let { pieces, question, done }: Props = $props();

  async function leaveOut(): Promise<void> {
    const work = () => commands.answerQuestion(pieces, question, { kind: 'leave_out' });
    if (await workspace.changeOrTell(work)) done();
  }
</script>

<button
  type="button"
  class="button self-start"
  disabled={pieces.length === 0}
  onclick={() => void leaveOut()}
>
  {m.leave_out()}
</button>
