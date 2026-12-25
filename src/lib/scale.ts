// How large the interface is drawn in the PC's window: as designed up to about 1480 × 860, then it grows with
// the window (text, pictures and buttons together), so that a large screen is filled instead of holding a small
// page in its middle. In steps, so that resizing the window does not redraw everything all the time.
export function windowScale(width: number, height: number): number {
  const k = Math.min(width / 1480, height / 860);
  return Math.round(Math.min(2.4, Math.max(1, k)) * 20) / 20;
}
