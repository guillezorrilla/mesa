---
type: added
---

An automation started by a pull request or a ticket now knows which one: a pull request run gets the event's link, check or author (quoting only trusted authors, as data), and opens on the pull request's branch or tells the session already on it; a ticket run starts as `mesa open --from` does.
