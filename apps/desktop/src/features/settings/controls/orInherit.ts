/** An empty field leaves the override out, so the profile's setting applies. */
export const orInherit = (parse: (text: string) => { value: unknown }) => (text: string) => {
  const { value } = parse(text);
  return { value: Array.isArray(value) && !value.length ? undefined : value };
};
