import type { CommandError } from '#lib/bindings/CommandError.js';

/** A command that failed, with the reason that Rust gave. */
export class CommandFailure extends Error {
  readonly code: string;
  readonly details: Readonly<Record<string, string>>;

  constructor(error: CommandError) {
    super(error.code);
    this.name = 'CommandFailure';
    this.code = error.code;
    this.details = error.details;
  }
}

function isCommandError(value: unknown): value is CommandError {
  return (
    typeof value === 'object' &&
    value !== null &&
    'code' in value &&
    typeof value.code === 'string' &&
    'details' in value &&
    typeof value.details === 'object' &&
    value.details !== null
  );
}

/** Everything that a command can throw, in one type. */
export function toFailure(reason: unknown): CommandFailure {
  if (reason instanceof CommandFailure) return reason;
  if (isCommandError(reason)) return new CommandFailure(reason);
  const text = reason instanceof Error ? reason.message : String(reason);
  return new CommandFailure({ code: 'unexpected', message_key: '', details: { reason: text } });
}
