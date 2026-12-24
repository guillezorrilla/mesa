/** What a person types. */
export type Typed = { name: string; ip: string };
export type Field = keyof Typed;
/** What stands in the steps: the user is the cloud's. */
export type Values = Typed & { user: string };

export const NOTHING: Typed = { name: '', ip: '' };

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

const PLACEHOLDER = /<(name|user|ip)>/;

/** Whether `text` still waits for one of them. */
export const waits = (text: string) => PLACEHOLDER.test(text);

/** `text` with the person's values in place; one not given yet keeps its placeholder. */
export const fill = (text: string, values: Values) =>
  text.replace(
    new RegExp(PLACEHOLDER, 'g'),
    (all, field: keyof Values) =>
      (field === 'user' ? values.user : clean(field, values[field])) || all,
  );
