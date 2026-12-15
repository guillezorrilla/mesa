// The vault's scope (CONTEXT.md, Vault scope): the one rule for which vault paths Mesa may touch.

/** Why a vault-relative path is out of the vault's scope. */
export type OutOfScope = 'outside the vault' | 'a vault internal' | 'a broken link';
