import { listen } from '@tauri-apps/api/event';
import type { DroppedFile } from '#lib/bindings/DroppedFile.js';
import type { PlanFinished } from '#lib/bindings/PlanFinished.js';
import type { PlanProgress } from '#lib/bindings/PlanProgress.js';
import type { Saved } from '#lib/bindings/Saved.js';
import type { SearchFinished } from '#lib/bindings/SearchFinished.js';
import type { SearchPreview } from '#lib/bindings/SearchPreview.js';
import type { SearchProgress } from '#lib/bindings/SearchProgress.js';

interface Payloads {
  'file://hover': boolean;
  'file://dropped': DroppedFile;
  'plan://progress': PlanProgress;
  'plan://finished': PlanFinished;
  'nesting://progress': SearchProgress;
  'nesting://improved': SearchPreview;
  'nesting://finished': SearchFinished;
  'project://saved': Saved;
}

/** One function for every event of the app. */
export type Handlers = { readonly [Name in keyof Payloads]: (payload: Payloads[Name]) => void };

function on<Name extends keyof Payloads>(
  name: Name,
  handler: Handlers[Name]
): Promise<() => void> {
  return listen<Payloads[Name]>(name, (event) => {
    handler(event.payload);
  });
}

/** Listens to all events until the returned function is called. */
export async function listenToAll(handlers: Handlers): Promise<() => void> {
  const stop = await Promise.all([
    on('file://hover', handlers['file://hover']),
    on('file://dropped', handlers['file://dropped']),
    on('plan://progress', handlers['plan://progress']),
    on('plan://finished', handlers['plan://finished']),
    on('nesting://progress', handlers['nesting://progress']),
    on('nesting://improved', handlers['nesting://improved']),
    on('nesting://finished', handlers['nesting://finished']),
    on('project://saved', handlers['project://saved'])
  ]);
  return () => {
    for (const end of stop) end();
  };
}
