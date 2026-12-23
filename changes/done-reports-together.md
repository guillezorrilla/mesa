---
type: changed
---

Done reports arrive together: when a worker finishes while others of the same session still work, its report waits up to 2 minutes for theirs, so the parent session wakes once instead of once per worker. Questions and failed or blocked reports still arrive at once, and the Crew panel says when a report waits.
