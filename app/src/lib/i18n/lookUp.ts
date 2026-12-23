import { m } from '#lib/paraglide/messages.js';

type Text = (inputs: Readonly<Record<string, string>>) => string;

/** All messages by their key. Rust names some of them at run time. */
const texts = new Map(Object.entries(m as unknown as Readonly<Record<string, Text>>));

/** The message with this key, or null if there is none. */
export function lookUp(key: string, inputs: Readonly<Record<string, string>> = {}): string | null {
  return texts.get(key)?.(inputs) ?? null;
}
