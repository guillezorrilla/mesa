/**
 * remove deletes a linked checkout; recycle resets it for reuse, detached at the default branch;
 * trash moves it, with its files and branch, into the profile's recycle/; cleanup prunes
 * missing registrations.
 */
export type WorktreeAction = 'remove' | 'recycle' | 'trash' | 'cleanup';
