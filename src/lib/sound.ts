// The scanner's sounds, made here with Web Audio (no sound files): heard without looking at the screen.

/** A note: its pitch (Hz), when it starts and how long it rings (seconds). */
export type Note = { hz: number; at: number; long: number };

/** Added: two notes going up; more cards at once, more pairs, each higher (four at most). */
export function addedNotes(cards: number): Note[] {
  return Array.from({ length: Math.min(4, Math.max(1, cards)) }, (_, i) => {
    const up = 2 ** ((i * 2) / 12);
    return [
      { hz: 1046.5 * up, at: i * 0.19, long: 0.12 },
      { hz: 1568 * up, at: i * 0.19 + 0.08, long: 0.3 },
    ];
  }).flat();
}

/** Already in the list, nothing added: one low, short note. */
export const AGAIN: Note[] = [{ hz: 440, at: 0, long: 0.16 }];

/** Puts notes into a sound context; each starts at once and fades out. */
export function ring(ctx: BaseAudioContext, notes: Note[], from = ctx.currentTime) {
  for (const n of notes) {
    const loud = ctx.createGain();
    const start = from + n.at;
    loud.gain.setValueAtTime(0.0001, start);
    loud.gain.exponentialRampToValueAtTime(0.3, start + 0.008);
    loud.gain.exponentialRampToValueAtTime(0.0001, start + n.long);
    loud.connect(ctx.destination);
    const wave = ctx.createOscillator();
    wave.type = "triangle";
    wave.frequency.value = n.hz;
    wave.connect(loud);
    wave.start(start);
    wave.stop(start + n.long + 0.02);
  }
}

let ctx: AudioContext | null = null;

/** Gets the sound ready, so the first one is not late. Call it when the scan screen opens. */
export function soundOn() {
  try {
    ctx ??= new AudioContext();
    void ctx.resume().catch(() => {});
  } catch {
    ctx = null; // No sound on this device: the screen and the vibration still tell.
  }
}

/** Lets the phone's sound rest once the scan screen is closed. */
export function soundOff() {
  void ctx?.suspend().catch(() => {});
}

/** Plays notes (the caller asks Settings › Scan sounds first). */
export function play(notes: Note[]) {
  soundOn();
  if (ctx) ring(ctx, notes, ctx.currentTime + 0.01);
}
