/**
 * Runs an asynchronous task for the latest value only. While one call is on its
 * way, newer values replace each other, so there is never a second call.
 */
export class Latest<T> {
  private waiting: { value: T } | null = null;
  private busy = false;

  constructor(private readonly task: (value: T) => Promise<void>) {}

  push(value: T): void {
    this.waiting = { value };
    if (!this.busy) void this.run();
  }

  /** Forgets a value that was not sent yet. */
  clear(): void {
    this.waiting = null;
  }

  private async run(): Promise<void> {
    this.busy = true;
    try {
      while (this.waiting) {
        const { value } = this.waiting;
        this.waiting = null;
        await this.task(value);
      }
    } finally {
      this.busy = false;
    }
  }
}
