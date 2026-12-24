/** The first letters of a name's or a slug's first two words: "Cedric Chou" is CC, "lee-park" is LP. */
export const initials = (name: string) =>
  name
    .split(/[\s._-]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((word) => word[0]?.toUpperCase() ?? '')
    .join('');
