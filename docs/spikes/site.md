# Publishing the Mesa site

2026-12-26, #1568

The existing Cloudflare Pages project serves the contents of `site/` on mesaai.dev. A commit to main can publish immediately. Keep that deployment, including the script restrictions on the privacy, share and invitation pages.

## Build and preview

With Node 24 and the workspace dependencies installed, run `pnpm site` from the repo root. Commit the generated pages with their sources. Preview with `pnpm -C apps/desktop exec vite ../../site --host 127.0.0.1`. Run `pnpm exec vitest run scripts/site.test.ts` to check internal links and search targets.

- Edit the tour and feature guides in `scripts/site/`. Use the app's dark appearance with invented projects in a throwaway profile for the images in `site/img/`.
- The generator uses the workspace's Markdown renderer to make ordinary HTML, raw Markdown and a search index. Search downloads that index on demand. The browser keeps the query local.
- The command reference comes from the checked output of `mesa help --agent --all`. Regenerate when changing commands or the source guides. After publication, refresh the changelog separately with `pnpm site:releases` (ADR-0063).

## Addresses

Redirect the old Pages host's public routes to mesaai.dev in `site/_redirects`. Keep the old origins for shares, buckets and invitations. A blanket redirect could strand a bucket whose CORS rules allow only its original origin. See [the two addresses](../shares.md#the-sites-two-addresses).

The local preview checks HTML, navigation, images and search. On Pages, check the old home and docs URLs for a 301, then open an invented share at each origin and verify the URL keeps its original host.
