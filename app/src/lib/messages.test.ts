import { expect, test } from 'vitest';
import en from '../../messages/en.json';
import tr from '../../messages/tr.json';

test('both languages have the same, non-empty messages', () => {
  expect(Object.keys(en).sort()).toEqual(Object.keys(tr).sort());
  for (const text of [...Object.values(en), ...Object.values(tr)]) {
    expect(text.trim()).not.toBe('');
  }
});
