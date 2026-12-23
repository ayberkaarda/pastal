import type { Attachment } from 'svelte/attachments';

/** Moves the focus to the heading of a screen when it appears. */
export const focusHeading: Attachment<HTMLElement> = (heading) => {
  heading.tabIndex = -1;
  heading.focus({ preventScroll: true });
  window.scrollTo(0, 0);
};
