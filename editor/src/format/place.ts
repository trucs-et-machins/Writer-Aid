/** A screen rectangle, in CSS pixels from the window's top left. */
export interface Box {
  top: number;
  bottom: number;
  left: number;
  right: number;
}

/** Where the floating toolbar goes, in window pixels; `null` hides it. */
export interface Spot {
  top: number;
  left: number;
}

/** Space between the selection and the toolbar. */
const GAP = 8;

/**
 * The toolbar's spot for a selection: centred above it, below when there is no room above,
 * kept inside `space` (the text on screen). Hidden when the selection is out of sight.
 */
export function placeBar(
  selection: Box,
  space: Box,
  size: { width: number; height: number },
): Spot | null {
  if (selection.bottom < space.top || selection.top > space.bottom) {
    return null;
  }
  const centre = (selection.left + selection.right) / 2;
  const widest = Math.max(space.left, space.right - size.width);
  const left = Math.min(Math.max(centre - size.width / 2, space.left), widest);
  const above = selection.top - GAP - size.height;
  if (above >= space.top) {
    return { top: above, left };
  }
  const below = selection.bottom + GAP;
  if (below + size.height <= space.bottom) {
    return { top: below, left };
  }
  return { top: space.top, left };
}

/**
 * Whether the toolbar docks at the bottom (above the keyboard and the thumb bar) instead of
 * floating: on touch screens, where the system's own selection menu floats over the text.
 */
export function docksOn(coarsePointer: boolean, windowWidth: number): boolean {
  return coarsePointer || windowWidth < 600;
}
