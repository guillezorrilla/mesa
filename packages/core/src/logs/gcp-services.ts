// The services the Logs tab's picker offers (CONTEXT.md, Cloud Logs): what each GCP project's
// entries of the last hour name, merged with what its resources list, so a service that logs
// rarely is offered too.

/** A service the picker offers: its GCP project, the kind of resource that logged it, its name. */
export type CloudService = { project: string; name: string; kind: string | null };
