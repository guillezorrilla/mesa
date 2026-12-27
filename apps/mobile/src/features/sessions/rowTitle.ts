/**
 * A session's title in words: Mesa names many sessions with a slug, which reads as its words
 * ("spike-tide-api" as "Spike tide api"); any other title is as it is.
 */
export const rowTitle = (title: string) => {
  if (!/^[a-z0-9]+(-[a-z0-9]+)+$/.test(title)) return title;
  const words = title.replaceAll('-', ' ');
  return words.charAt(0).toUpperCase() + words.slice(1);
};
