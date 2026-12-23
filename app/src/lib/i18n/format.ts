import { language } from './language.svelte';

const HARD_SPACE = '\u00a0';
const formats = new Map<string, Intl.NumberFormat>();

function numberFormat(digits: number, fixed: boolean): Intl.NumberFormat {
  const key = `${language.current} ${digits} ${fixed}`;
  let format = formats.get(key);
  if (!format) {
    format = new Intl.NumberFormat(language.current, {
      minimumFractionDigits: fixed ? digits : 0,
      maximumFractionDigits: digits
    });
    formats.set(key, format);
  }
  return format;
}

/** A number with exactly this many digits after the comma. */
export function fixed(value: number, digits: number): string {
  // Without a "-0,0" for a tiny negative number.
  return numberFormat(digits, true).format(Number(value.toFixed(digits)) + 0);
}

/** A number with at most this many digits after the comma. */
export function short(value: number, digits = 2): string {
  return numberFormat(digits, false).format(value);
}

/** Text for an input field: no separators between thousands. */
export function editable(value: number, digits: number): string {
  const text = new Intl.NumberFormat(language.current, {
    maximumFractionDigits: digits,
    useGrouping: false
  });
  return text.format(value);
}

/** Per cent, written in the order of the language: %83,4 or 83.4%. */
export function percent(value: number, digits = 1): string {
  const text = fixed(value, digits);
  return language.current === 'tr' ? `%${text}` : `${text}%`;
}

/** Per cent without needless digits, for limits that a person typed. */
export function limit(value: number): string {
  const text = short(value, 2);
  return language.current === 'tr' ? `%${text}` : `${text}%`;
}

/** Millimetres, written in centimetres. */
export function cm(mm: number, digits = 1): string {
  return `${fixed(mm / 10, digits)}${HARD_SPACE}cm`;
}

/** Millimetres, written in centimetres without needless digits. */
export function shortCm(mm: number): string {
  return `${short(mm / 10, 1)}${HARD_SPACE}cm`;
}

/** Millimetres, written in metres. */
export function metres(mm: number, digits = 2): string {
  return `${fixed(mm / 1000, digits)}${HARD_SPACE}m`;
}

/** Millimetres, written in millimetres. */
export function millimetres(mm: number, digits = 2): string {
  return `${short(mm, digits)}${HARD_SPACE}mm`;
}

/** The size of a piece: centimetres up to two metres, then metres. */
export function extent(mm: number): string {
  return mm < 2000 ? cm(mm) : metres(mm);
}

/** Degrees. */
export function degrees(value: number, digits = 1): string {
  return `${short(value, digits)}°`;
}

/** Seconds as 1:26. */
export function clock(seconds: number): string {
  const whole = Math.max(0, Math.round(seconds));
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`;
}

/** A day, for the list of orders. */
export function day(milliseconds: number): string {
  return new Intl.DateTimeFormat(language.current === 'tr' ? 'tr' : 'en-GB', {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric'
  }).format(milliseconds);
}

/** A time of day, with the day unless it is today. */
export function moment(milliseconds: number, now = Date.now()): string {
  const locale = language.current === 'tr' ? 'tr' : 'en-GB';
  const time = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' });
  const today = day(milliseconds) === day(now);
  return today ? time.format(milliseconds) : `${day(milliseconds)} ${time.format(milliseconds)}`;
}

/** Joins words with commas and a final "and". */
export function list(words: readonly string[]): string {
  return new Intl.ListFormat(language.current, { type: 'conjunction' }).format(words);
}
