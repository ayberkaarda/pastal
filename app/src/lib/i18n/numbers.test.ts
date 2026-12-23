import { expect, test } from 'vitest';
import { parseCount, parseNumber } from './numbers';

test('comma and point are both decimal signs', () => {
  expect(parseNumber('12,5')).toBe(12.5);
  expect(parseNumber('12.5')).toBe(12.5);
  expect(parseNumber(' 1 500 ')).toBe(1500);
  expect(parseNumber(',5')).toBe(0.5);
  expect(parseNumber('5,')).toBe(5);
  expect(parseNumber('−3')).toBe(-3);
});

test('anything else is not guessed', () => {
  for (const text of ['', ' ', '-', ',', '1.234,5', '1,2,3', '12cm', '1e3', 'NaN', 'Infinity']) {
    expect(parseNumber(text)).toBeNull();
  }
});

test('counts are whole and not negative', () => {
  expect(parseCount(' 120 ')).toBe(120);
  expect(parseCount('0')).toBe(0);
  for (const text of ['', '-1', '1,5', '1.5', '12a', '1234567890']) expect(parseCount(text)).toBeNull();
});
