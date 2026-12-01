/** Beside the pointer, clear of the arrow it is drawn as. */
const RIGHT = 12;
const BELOW = 18;
const ABOVE = 8;
/** How near the edges of its room a tip may come. */
const EDGE = 4;

/**
 * The top left corner of a tip beside the pointer: below it and to the right,
 * or above it where there is no room below. `room` is what it stays inside.
 */
export function placeTip(pointer, size, room) {
  const below = pointer.y + BELOW;
  const fits = below + size.height + EDGE <= room.bottom;
  const x = Math.min(pointer.x + RIGHT, room.right - size.width - EDGE);
  const y = fits ? below : pointer.y - size.height - ABOVE;
  return { x: Math.round(Math.max(x, room.left + EDGE)), y: Math.round(Math.max(y, room.top + EDGE)) };
}
