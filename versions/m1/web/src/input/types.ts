export interface Controls {
  /** Left (-1) to right (1). */
  stick: number;
  /** Full brake (-1) to full gas (1). */
  pedal: number;
}

export interface InputSource {
  read(): Controls;
  /** Lets go of everything, for example when the page is hidden. */
  release(): void;
}
