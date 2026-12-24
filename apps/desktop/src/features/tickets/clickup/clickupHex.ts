/** A hex color ClickUp gives, as CSS; undefined for anything else. */
export const clickupHex = (color: string | undefined) =>
  color && /^#[0-9a-f]{3,8}$/i.test(color) ? color : undefined;
