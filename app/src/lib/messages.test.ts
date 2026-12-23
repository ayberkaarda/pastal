import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import en from '../../messages/en.json';
import tr from '../../messages/tr.json';

type Message = string | readonly { readonly match: Readonly<Record<string, string>> }[];
const LANGUAGES = [tr, en] as readonly Readonly<Record<string, Message>>[];

function rust(path: string): string {
  return readFileSync(new URL(`../../../${path}`, import.meta.url), 'utf8');
}

/** The part of a Rust file from the line with `start` to the end of that item. */
function item(source: string, start: string): string {
  const from = source.indexOf(start);
  expect(from, `${start} is not in the Rust source any more`).toBeGreaterThan(-1);
  const rest = source.slice(from);
  const indent = /[^\n]*$/.exec(source.slice(0, from))?.[0] ?? '';
  return rest.slice(0, rest.indexOf(`\n${/^\s*/.exec(indent)?.[0] ?? ''}}\n`));
}

function strings(text: string, pattern: RegExp): string[] {
  return [...new Set([...text.matchAll(pattern)].map((match) => match[1] ?? ''))];
}

function variants(name: string): string[] {
  const list = item(rust('crates/pastal-project/src/view.rs'), `pub enum ${name} `);
  return strings(list, /^ {4}([A-Z]\w+)[,(]/gm).map((variant) =>
    variant.replace(/(?<=.)[A-Z]/g, (letter) => `_${letter}`).toLowerCase()
  );
}

function expectTexts(keys: readonly string[], atLeast: number): void {
  expect(keys.length).toBeGreaterThanOrEqual(atLeast);
  for (const messages of LANGUAGES) {
    expect(keys.filter((key) => messages[key] === undefined)).toEqual([]);
  }
}

test('both languages have the same, non-empty messages', () => {
  expect(Object.keys(en).sort()).toEqual(Object.keys(tr).sort());
  for (const messages of LANGUAGES) {
    for (const message of Object.values(messages)) {
      const texts =
        typeof message === 'string'
          ? [message]
          : message.flatMap(({ match }) => Object.values(match));
      for (const text of texts) expect(text.trim()).not.toBe('');
    }
  }
});

test('every error code of the Rust side has a text', () => {
  const core = item(rust('crates/pastal-project/src/error.rs'), 'pub fn code(');
  const desk = rust('app/src-tauri/src/desk.rs');
  const codes = [...strings(core, /=> "(\w+)"/g), ...strings(desk, /failure\("(\w+)"\)/g)];
  expectTexts(
    codes.map((code) => `error_${code}`),
    35
  );
});

test('every note, skipped element and refused block has a text', () => {
  const source = rust('crates/pastal-project/src/import.rs');
  const names = (start: string) => strings(item(source, start), /"(\w+)"/g);
  const notes = strings(item(source, 'fn note('), /\(\s*"(\w+)",\s*vec!/g);
  expectTexts(notes.flatMap((kind) => [`note_${kind}`, `note_${kind}_title`]), 40);
  expectTexts(names('fn entity_name(').map((reason) => `entity_${reason}`), 5);
  expectTexts(names('fn reject_name(').map((reason) => `reject_${reason}`), 9);
});

test('every violation has a title and an explanation', () => {
  expectTexts(variants('ViolationKind').flatMap((kind) => [`violation_${kind}`, `violation_${kind}_detail`]), 24);
  expectTexts(variants('EdgeName').map((edge) => `edge_${edge}`), 4);
});
