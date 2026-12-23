import type { LeftOutView } from '#lib/bindings/LeftOutView.js';
import type { NoteView } from '#lib/bindings/NoteView.js';
import { m } from '#lib/paraglide/messages.js';
import { short } from './format';
import { lookUp } from './lookUp';

/** The heading of all notes of one kind. */
export function noteTitle(kind: string): string {
  return lookUp(`note_${kind}_title`) ?? kind;
}

/** What one note says. */
export function noteText(note: NoteView): string {
  const values = { ...note.values };
  for (const key of ['gap', 'distance']) {
    if (values[key] !== undefined) values[key] = short(Number(values[key]));
  }
  if (values['reason'] !== undefined) {
    values['reason'] = lookUp(`entity_${values['reason']}`) ?? values['reason'];
  }
  return lookUp(`note_${note.kind}`, values) ?? note.kind;
}

/** Where in the file a note belongs, or null if the file has no such place. */
export function notePlace(note: NoteView): string {
  const { block, line } = note.values;
  const at = m.note_line({ line: line ?? '' });
  return block === undefined ? at : `${block}, ${at}`;
}

export function rejectText({ reason }: LeftOutView): string {
  return lookUp(`reject_${reason}`) ?? reason;
}
