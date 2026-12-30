# Backend sessions in API Studio

`mesa api draft <project> [--checkout <path>] --json` prepares unsent requests from the OpenAPI files and literal route declarations a checkout changed. The session shows the same answer above its chat or terminal, with the Git panel open or closed. It never starts a server, sends a request or writes the library.

## What it compares

- The checkout against the point its branch left the default branch, so commits, renames and removals made by the session still count. On the default branch it compares with the commit last saved in API Studio, else with HEAD.
- One collection per project and checkout. One request per method and path.
- A route that changed its path arrives as one update to review when it is the only one of its method and depth missing from the file, and the only one added. The CLI maps the old ID to the new one in `moves` and counts it once in `changed`. API Studio asks before applying it. Mesa follows file renames reported by Git. It skips routes you kept after retirement, old routes already removed from the linked draft, and destinations already in your saved collection.
- Pairing needs the old route in the saved library or in the comparison commit. If you opened a draft and renamed a route before saving or committing it, Mesa shows one retirement and one addition. Your edited request stays until you accept the removal.

A deleted file is checked again before retirement. If you restored it since the Git scan, Mesa reads the restored operations. An invalid or unreadable source produces a warning instead of retirements.

## Which server

A declared `localhost` address becomes the collection variable `baseUrl`. Its value is, in order: the declared address when a session in this checkout serves its port, the only local address those sessions printed and still serve, or the declared address. The last is marked as not running. If another checkout owns that listener or Mesa cannot verify its process directory, Mesa leaves the generated address unset. A new port changes the variable and leaves the requests alone. An address you edited stays. A generated address is removed when no server can be selected. To confirm a port, Mesa checks that each listener runs from the checkout or a directory inside it. Listeners in nested Git repositories and worktrees belong to those checkouts.

A checkout whose only running server is a web app gets that address, with a note to verify it. Two running servers with no declared match leave the choice to you.

## What is inferred

Each request's notes say which inputs to supply, whether its body, route or status is a guess, and whether its credential is a placeholder. References in a specification are not followed, so a body that is only a `$ref` is marked missing.

## Limits

- Routes are read from literal Express, Fastify, Flask and FastAPI declarations. Router prefixes are not resolved.
- At most four specifications and 24 route files are read per look.
- Drafts and reviews live in the open studio until Save all. Pinned examples last until the library reloads.
