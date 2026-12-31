# API Studio against a real public API

Date: 2026-12-31 (#1882). Build: the debug CLI and the app's screens of pull request 1980, in a throwaway profile that was deleted after.

The API is [PokeAPI](https://pokeapi.co), which is public, read-only and needs no account. Only GET requests to `/api/v2/pokemon/pikachu/` and `/api/v2/pokemon-species/pikachu/` were sent, fewer than ten in all. No credentials, cookies or personal data were used. Its answers may be cached for a day and came from its CDN's cache.

| Step | Result |
| --- | --- |
| Import an invented Postman collection of two requests with test scripts | Both ready: 5 and 3 checks, one captured value, one rule that ends the run. The first attempt blocked one request on `.to.include` for a header, which Mesa now translates |
| Send one request from the CLI | HTTP 200, 350,806 bytes, 73 ms, 5 of 5 checks passed |
| Save the collection, then run the saved copy from the CLI | 2 of 2 passed, 121 and 107 ms. The species name came from the first answer |
| Import and run the same collection on screen | 2 of 2 passed, 56 and 52 ms |
| Export the Postman template and import it again | Names, routes, values and checks are left out by design. The export refused a collection with captures or rules at the time. It now carries status and time checks, names the rest on each request and holds a request that needs it |
| Fill in the base URL and routes, and run the reimport | 2 of 2 passed, no checks |

The screens ran in headless Chromium with the real CLI behind them, not in the packaged window.
