export function needsFocusReveal(
  rect: Pick<DOMRect, 'top' | 'bottom' | 'left' | 'right'>,
  width: number,
  height: number,
) {
  return rect.top < 0 || rect.left < 0 || rect.right > width || rect.bottom > height;
}

export function focusBoundary(index: number, count: number, backwards: boolean): number | null {
  if (!count) return null;
  if (index < 0 || index === (backwards ? 0 : count - 1)) return backwards ? count - 1 : 0;
  return null;
}
