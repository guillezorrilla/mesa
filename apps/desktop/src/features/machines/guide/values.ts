export type Values = { name: string; user: string; project: string; zone: string; ip: string };
export type Field = keyof Values;

export const NO_VALUES: Values = {
  name: '',
  user: 'mesa',
  project: '',
  zone: 'us-central1-a',
  ip: '',
};

/**
 * What is kept of a typed value: only what a name or an address holds. The values go into commands,
 * and a shell reads each of these characters as itself, in quotes and out of them.
 */
export const clean = (field: Field, value: string) =>
  field === 'name'
    ? value
        .toLowerCase()
        .replace(/[^a-z0-9-]/g, '')
        .replace(/^[^a-z]+/, '')
        .slice(0, 40)
    : value
        .trim()
        .replace(/[^A-Za-z0-9._:-]/g, '')
        .replace(/^-+/, '');

/** Whether `text` still waits for one of them. */
export const waits = (text: string) => /<(name|user|project|zone|ip)>/.test(text);

/** `text` with the person's values in place; one not given yet keeps its placeholder. */
export const fill = (text: string, values: Values) =>
  text.replace(
    /<(name|user|project|zone|ip)>/g,
    (all, field: Field) => clean(field, values[field]) || all,
  );
