import { getLocale, overwriteGetLocale, setLocale, type Locale } from '#lib/paraglide/runtime.js';

let current: Locale = $state(getLocale());

// Messages read the language through this function, so every text on the page
// follows a change without a reload.
overwriteGetLocale(() => current);

export const language = {
  get current(): Locale {
    return current;
  },
  choose(locale: Locale): void {
    void setLocale(locale, { reload: false });
    current = locale;
  }
};
