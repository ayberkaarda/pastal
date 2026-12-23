import type { Edit } from '#lib/bindings/Edit.js';

/**
 * Sends edits one after the other. Small steps of the same piece that wait for
 * their turn are added up, so that a held arrow key does not build a queue.
 */
export class EditQueue {
  private readonly waiting: Edit[] = [];
  private busy = false;

  constructor(private readonly send: (edit: Edit) => Promise<void>) {}

  get nothingWaits(): boolean {
    return this.waiting.length === 0;
  }

  push(edit: Edit): void {
    const last = this.waiting[this.waiting.length - 1];
    if (edit.kind === 'nudge' && last?.kind === 'nudge' && last.placement === edit.placement) {
      this.waiting[this.waiting.length - 1] = {
        ...last,
        dx: last.dx + edit.dx,
        dy: last.dy + edit.dy
      };
    } else {
      this.waiting.push(edit);
    }
    if (!this.busy) void this.run();
  }

  private async run(): Promise<void> {
    this.busy = true;
    try {
      for (let edit = this.waiting.shift(); edit; edit = this.waiting.shift()) {
        await this.send(edit);
      }
    } finally {
      this.waiting.length = 0;
      this.busy = false;
    }
  }
}
