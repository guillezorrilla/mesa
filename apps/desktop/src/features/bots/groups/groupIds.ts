/** The id of the group that the chat `id` is of: `g1` of `g1~2`. */
export const groupOf = (id: string) => id.split('~')[0] ?? id;

/** Where it is kept until when the person read a group. */
export const seenKey = (group: string) => `mesa.bots.group.${group}.seen`;
