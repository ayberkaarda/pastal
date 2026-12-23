/** How a piece looks right now. */
export interface Look {
  readonly violated: boolean;
  /** Only wrong because of the chosen piece, which is marked instead. */
  readonly partner?: boolean;
  readonly selected: boolean;
  /** The pattern of the cloth shows through the piece. */
  readonly patterned: boolean;
}

/** A partner of a violation keeps its colours and only gets a red line. */
export function settled(look: Look): Look {
  return look.partner ? { ...look, violated: false } : look;
}
