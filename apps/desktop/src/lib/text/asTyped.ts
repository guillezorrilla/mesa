/**
 * For every text field: what is typed stays as it was typed, never corrected or capitalized by the
 * system. The line under a misspelled word is `spellCheck`, which this leaves alone.
 */
export const AS_TYPED = { autoCorrect: 'off', autoCapitalize: 'off' } as const;
