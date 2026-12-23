import { afterEach, expect, test } from 'vitest';
import { clock, cm, editable, extent, fixed, limit, metres, millimetres, moment, percent, short } from './format';
import { language } from './language.svelte';
import { parseNumber } from './numbers';

afterEach(() => {
  language.choose('tr');
});

test('numbers follow the language', () => {
  expect(percent(83.42)).toBe('%83,4');
  expect(limit(3)).toBe('%3');
  expect(metres(4940)).toBe('4,94\u00a0m');
  expect(cm(719)).toBe('71,9\u00a0cm');
  expect(short(1234.5)).toBe('1.234,5');
  language.choose('en');
  expect(percent(83.42)).toBe('83.4%');
  expect(metres(4940)).toBe('4.94\u00a0m');
  expect(short(1234.5)).toBe('1,234.5');
});

test('a tiny negative number has no sign', () => {
  expect(fixed(-0.004, 1)).toBe('0,0');
  expect(fixed(-0.06, 1)).toBe('-0,1');
});

test('lengths change their unit where a workshop would', () => {
  expect(extent(719)).toBe('71,9\u00a0cm');
  expect(extent(7190)).toBe('7,19\u00a0m');
  expect(millimetres(1.96, 1)).toBe('2\u00a0mm');
});

test('a field can read what it shows', () => {
  for (const locale of ['tr', 'en'] as const) {
    language.choose(locale);
    expect(parseNumber(editable(12345.6, 1))).toBe(12345.6);
  }
});

test('times', () => {
  expect(clock(86)).toBe('1:26');
  expect(clock(-3)).toBe('0:00');
  const now = new Date(2026, 11, 23, 14, 0).getTime();
  expect(moment(new Date(2026, 11, 23, 13, 50).getTime(), now)).toBe('13:50');
  expect(moment(new Date(2026, 11, 22, 13, 50).getTime(), now)).toBe('22.12.2026 13:50');
});
