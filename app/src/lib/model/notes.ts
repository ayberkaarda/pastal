import type { NoteView } from '#lib/bindings/NoteView.js';

/** The notes of a file, sorted by what they are about. */
export function groupNotes(notes: readonly NoteView[]): readonly (readonly [string, NoteView[]])[] {
  const kinds = new Map<string, NoteView[]>();
  for (const note of notes) kinds.set(note.kind, [...(kinds.get(note.kind) ?? []), note]);
  return [...kinds];
}
