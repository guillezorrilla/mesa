// The GCP projects the Cloud Logs setup offers (CONTEXT.md, Cloud Logs), with the organizations
// and folders they sit in, as the Cloud Console groups them.

/** A project the account sees, and its parent: `organizations/<id>` or `folders/<id>`, if any. */
export type CloudProject = { id: string; name: string; parent?: string };
/** An organization or folder, by `organizations/<id>` or `folders/<id>`, with its parent. */
export type CloudProjectGroup = { name: string; parent?: string };
