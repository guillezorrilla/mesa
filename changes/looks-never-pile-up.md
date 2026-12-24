---
type: fixed
---

Mesa no longer slows the Mac down with hundreds of waiting processes when many sessions work at once: a list that is read again and again has one read running and one waiting, one that hangs is stopped, and reading the bots takes no lock and writes nothing. A busy Mac no longer shows "a session record does not read" for records that are fine, and a failure that passes by itself is not told.
