import type { CommandError } from '../src/lib/bindings/CommandError.js';

/** What the tests can reach on the page. */
export interface TestHook {
  /** Commands that fail instead of being sent, by their name. */
  readonly failures: Record<string, CommandError | undefined>;
  /** How many calls of each command were sent. */
  readonly calls: Record<string, number>;
  /** The most calls of one command that were on their way at once. */
  readonly parallel: Record<string, number>;
  /** What the content security policy has blocked. */
  readonly blocked: string[];
  /** Hands an event to the page as if the app had sent it. */
  readonly emit: (name: string, payload: unknown) => void;
}

declare global {
  interface Window {
    pastalTest: TestHook;
  }
}

interface Listener {
  readonly event: string;
  readonly handler: number;
}

/**
 * Stands in for the inside of Tauri. It sends commands to the bridge and
 * fetches events from there. Runs in the page, so it cannot use anything from
 * outside of the function.
 */
export function installTransport(address: string): void {
  const callbacks = new Map<number, (payload: unknown) => void>();
  const listeners = new Map<number, Listener>();
  const failures: TestHook['failures'] = {};
  const calls: TestHook['calls'] = {};
  const parallel: TestHook['parallel'] = {};
  const running: Record<string, number> = {};
  const blocked: string[] = [];
  document.addEventListener('securitypolicyviolation', (event) => {
    blocked.push(`${event.violatedDirective}: ${event.blockedURI} ${event.sample}`);
  });
  let next = 1;
  let polling = false;

  function emit(event: string, payload: unknown): void {
    for (const [id, listener] of listeners) {
      if (listener.event === event) callbacks.get(listener.handler)?.({ event, id, payload });
    }
  }

  async function poll(): Promise<void> {
    // A page that was loaded again must not get old events a second time.
    let seen = Number(sessionStorage.getItem('events') ?? '0');
    for (;;) {
      const response = await fetch(`${address}/events/${seen}`);
      const events = (await response.json()) as { event: string; payload: unknown }[];
      seen += events.length;
      sessionStorage.setItem('events', String(seen));
      for (const { event, payload } of events) emit(event, payload);
    }
  }

  async function send(command: string, args: unknown): Promise<unknown> {
    const failure = failures[command];
    if (failure) {
      // Tauri rejects with plain data, too.
      throw failure;
    }
    calls[command] = (calls[command] ?? 0) + 1;
    running[command] = (running[command] ?? 0) + 1;
    parallel[command] = Math.max(parallel[command] ?? 0, running[command]);
    try {
      const response = await fetch(`${address}/invoke/${command}`, {
        method: 'POST',
        body: JSON.stringify(args ?? {})
      });
      const answer: unknown = await response.json();
      if (!response.ok) throw answer;
      return answer;
    } finally {
      running[command] -= 1;
    }
  }

  function listen({ event, handler }: Listener): number {
    const id = next++;
    listeners.set(id, { event, handler });
    if (!polling) {
      polling = true;
      // Ends with the page.
      poll().catch(() => undefined);
    }
    return id;
  }

  Object.assign(window, {
    pastalTest: { failures, calls, parallel, blocked, emit } satisfies TestHook,
    __TAURI_INTERNALS__: {
      transformCallback: (callback: (payload: unknown) => void) => {
        const id = next++;
        callbacks.set(id, callback);
        return id;
      },
      unregisterCallback: (id: number) => callbacks.delete(id),
      invoke: (command: string, args: unknown) => {
        if (command === 'plugin:event|listen') return Promise.resolve(listen(args as Listener));
        if (command === 'plugin:event|unlisten') return Promise.resolve(null);
        return send(command, args);
      }
    },
    __TAURI_EVENT_PLUGIN_INTERNALS__: {
      unregisterListener: (_event: string, id: number) => listeners.delete(id)
    }
  });
}
