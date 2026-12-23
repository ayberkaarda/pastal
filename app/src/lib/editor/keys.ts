import type { Direction } from '#lib/bindings/Direction.js';
import type { MarkerEditor } from '#lib/state/editor.svelte.js';

const ARROWS: Readonly<Record<string, readonly [number, number, Direction]>> = {
  ArrowLeft: [-1, 0, 'left'],
  ArrowRight: [1, 0, 'right'],
  ArrowUp: [0, 1, 'up'],
  ArrowDown: [0, -1, 'down']
};

export interface KeyTarget {
  readonly editor: MarkerEditor;
  /** Moves the picture, if no piece is chosen. Pixels to the right and up. */
  readonly scroll: (dx: number, dy: number) => void;
  /** Called when a key asked for something that is not allowed. */
  readonly refuse: () => void;
}

/** Runs the key of the editor. Returns false if the key means nothing here. */
export function pressKey(event: KeyboardEvent, { editor, scroll, refuse }: KeyTarget): boolean {
  const control = event.ctrlKey || event.metaKey;
  if (event.altKey) return false;
  const arrow = ARROWS[event.key];
  if (arrow) {
    const [dx, dy, direction] = arrow;
    if (editor.selected === null) scroll(dx * 80, dy * 80);
    else if (control) editor.slide(direction);
    else editor.nudge(dx * (event.shiftKey ? 0.1 : 1), dy * (event.shiftKey ? 0.1 : 1));
    return true;
  }
  const key = event.key.toLowerCase();
  if (control) {
    if (key === 'z' && !event.shiftKey) editor.undo();
    else if (key === 'y' || key === 'z') editor.redo();
    else return false;
    return true;
  }
  switch (key) {
    case 'r':
      if (editor.selected !== null && !editor.turn()) refuse();
      return true;
    case 'l':
      editor.toggleLock();
      return true;
    case '0':
      editor.straighten();
      return true;
    case 'backspace':
      editor.putBack();
      return true;
    default:
      return false;
  }
}
