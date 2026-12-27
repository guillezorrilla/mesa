# Phone latency, #1325

Measured December 25-26, 2026. A Node phone and the Rust 1.4.2 listener shared one Mac, using an isolated profile with 30 invented sessions. Relay calls crossed the internet to the deployed Broker. Direct calls used the Mac's LAN address on that same machine. Neither path measures a cellular connection or an iPhone's UI.

## Home timings

Milliseconds, upper median / maximum. Each path used five opens, 50 consecutive list calls, ten interleaved rounds, eight events per push row and three pictures. All of those calls returned. Each row uses one complete run per path. The repeated list calls benefit from a warm board.

| Operation | Relay | Direct |
| --- | ---: | ---: |
| Open to first session list | 356 / 398 | 359 / 469 |
| Open to confirmed direct call | n/a | 464 / 520 |
| List, 50 in a row | 129 / 247 | 22 / 23 |
| List, interleaved | 483 / 512 | 399 / 547 |
| Short conversation | 134 / 142 | 27 / 37 |
| 7 MB transcript | 141 / 217 | 47 / 71 |
| Prompt | 189 / 211 | 43 / 66 |
| Changes | 297 / 409 | 214 / 340 |
| Send | 501 / 861 | 566 / 684 |
| Reply to watch, short | 916 / 1384 | 833 / 1291 |
| Reply to watch, 7 MB | 979 / 1388 | 751 / 875 |
| Board change to watch | 3215 / 6618 | 2770 / 3616 |
| 400 KB picture (134 parts) | 830 / 852 | 168 / 247 |

For pushes the start is the Mac event, excluding the synthetic agent's delay. An earlier eight-round relay run saw 142 / 186 ms short and 159 / 223 ms long. Simulating an unreachable direct socket gave 331 / 776 ms to list over the relay. A separate retry while the local measurement proxy was absent timed out. Reconnecting the isolated listener restored the test.

## Board updates after #1802

On December 26 the optimized Mac listener from 0a154d697 pushed each changed worker to the watcher. Same home network, machine and invented sessions as above. Times start at the Mac event. Each cell is the upper median / maximum in ms over eight events.

| Route | Original | File notifications alone | With phone-only board reads |
| --- | ---: | ---: | ---: |
| Relay | 3215 / 6618 | 1799 / 3512 | 902 / 1207 |
| Direct | 2770 / 3616 | 1592 / 2405 | 828 / 1098 |

Both medians fell below one second. Individual changes still took longer. The listener wakes on file changes, combines bursts and skips desktop-only work such as Git line counts. Periodic reads still catch missed events. In the repeat runs the phone send command queued work instead of triggering the invented agent, so the driver typed the same marker in its test terminal. The measured interval excludes that input step and the agent's delay. A separate paired CLI fixture checks the watcher gets only the changed worker. These are listener-to-client measurements, without a rendering time.

## Connection and transcript follow-up, #1327

December 26, 2026. A release listener with #1802 and #1327 ran on the same Mac. After one cold discovery (1,453 ms to list, mixed route), the client kept the verified address in memory across four opens. Each first list used the LAN, median 97 ms, maximum 116 ms. The next 50 LAN list calls took 24 / 35 ms. No phone Keychain or rendering time is included.

### Relay client in Docker

A Linux ARM64 client in Docker Desktop used the deployed relay from the same home connection. The delay trial held back client WebSocket messages 75 ms each way and delayed the open notification 150 ms. No drops, throttling or radio handoff were simulated. Each entry is median / maximum in ms. Each of the four runs completed all 88 samples.

| Operation | n | Home before | Home after | Added delay before | Added delay after |
| --- | ---: | ---: | ---: | ---: | ---: |
| First list | 5 | 349 / 653 | 348 / 1377 | 816 / 1205 | 923 / 1960 |
| Consecutive lists | 50 | 128 / 213 | 128 / 228 | 279 / 638 | 295 / 1501 |
| Interleaved list | 5 | 422 / 516 | 458 / 844 | 651 / 710 | 486 / 610 |
| Short conversation | 5 | 159 / 210 | 133 / 158 | 291 / 361 | 285 / 398 |
| 7 MB transcript | 5 | 151 / 205 | 201 / 318 | 338 / 484 | 295 / 397 |
| Prompt | 5 | 141 / 173 | 166 / 217 | 292 / 297 | 281 / 406 |
| Changes | 5 | 273 / 310 | 522 / 614 | 447 / 528 | 439 / 1053 |
| Send | 5 | 449 / 599 | 874 / 1052 | 624 / 751 | 744 / 1653 |
| 400 KB picture | 3 | 912 / 924 | 1404 / 1441 | 1051 / 1064 | 1369 / 1616 |

With added delay, all five first lists arrived inside two seconds, the consecutive list median was below 500 ms, all five long reads took under three seconds, and none of 50 consecutive calls timed out. The separate sends and pictures still exceed 500 ms at the median. Several maxima increased under concurrent build load. These trials do not establish a general relay speedup or cellular performance.

### Watch delivery and recovery

A 7 MB invented transcript gained one turn. The regression read 16,463 bytes, including a 16 KiB overlap to catch recent rewrites. It compared the resulting phone detail with a fresh read. File replacement and shrinking reset the reader. A writer that edits older content outside the overlap while growing the same file can still require a fresh watch.

With the 200 ms write debounce, under concurrent compilation, eight 7 MB pushes took 1261 / 1802 ms relay and 915 / 1006 ms direct. With a 50 ms debounce and the same 500 ms limit between pushes, eight took 968 / 1359 and 785 / 1064. Then the client with the network handoff fixes ran direct first, 16 events per cell. The same invented terminal driver and Mac event markers as the board retest were used.

| Watch | Original relay | Repeat relay | Original direct | Repeat direct |
| --- | ---: | ---: | ---: | ---: |
| Short | 916 / 1384 | 808 / 1159 | 833 / 1291 | 659 / 1017 |
| 7 MB | 979 / 1388 | 788 / 1144 | 751 / 875 | 756 / 1221 |

The long relay median improved by 191 ms. The direct median missed the original by 5 ms and its maximum increased. Host load differed across runs, so the smaller read alone does not establish an end-to-end improvement on both paths.

In a separate local Wrangler test the Broker still answered the phone while simulated Mac heartbeats stopped. The phone reported the Mac unavailable 9.803 seconds later. This measures the local upgraded protocol. The deployed Broker was unchanged.

### Avoiding repeated process scans

An initial burst trial used the same 16 synthetic replies per cell, direct first. During a burst, the phone can use the last Claude process list for up to five seconds as a provisional input. Newer hooks take precedence. The listener defers starts and exits that depend on provisional process data. The normal 15 second fallback is outside that window.

| Watch | Original relay | Burst relay | Original direct | Burst direct |
| --- | ---: | ---: | ---: | ---: |
| Short | 916 / 1384 | 710 / 919 | 833 / 1291 | 544 / 832 |
| 7 MB | 979 / 1388 | 662 / 912 | 751 / 875 | 635 / 1305 |

All 64 updates arrived. The long-session medians improved by 317 ms over the relay and 116 ms direct compared with the original home sample. The direct maximum was worse. These medians describe consecutive changes a few seconds apart. A single reply after a quiet period can still require a new process scan.

After review, d31d3b0bd requests a fresh listing for permission waits and saves changes to independent rows during a burst. We repeated the same trial. All 64 updates arrived. The long-session median fell by 352 ms on the relay and 133 ms direct from the original sample. The slowest direct delivery took 385 ms longer than the original maximum.

| Watch | Relay median / max (ms) | Direct median / max (ms) |
| --- | ---: | ---: |
| Short | 757 / 1062 | 581 / 989 |
| 7 MB | 627 / 973 | 618 / 1260 |

### Full 150-part reply

On the same home connection with d31d3b0bd, a temporary file in the invented project held 102,000 copies of U+001F. JSON escapes each one as six ASCII bytes, giving 612,000 bytes before the envelope. A one-off variant of the big probe requested that text file with the usual file call and compared the returned text to the input. Each of the six replies had 150 incoming parts matched by RPC id. No timeout or content mismatch occurred.

| Route | Call median / max (ms) | First to last part median / max (ms) |
| --- | ---: | ---: |
| Direct | 132 / 135 | 68 / 71 |
| Deployed relay | 1070 / 1125 | 811 / 867 |

The longest gap from first to last part was under the eight-second assembly limit. This leaves cellular performance and loss during a transfer untested.

## Relay breakdown

Estimated medians in ms. Only completed calls with one request and one reply, adjacent Broker IDs and matching frame sizes at the tap qualify. New traces match the RPC identifier. The report omits discovery, ambiguous exchanges and multipart calls from this table and from clock calibration. It estimates clock offsets from the fastest qualifying trip. The inbound hops include Broker work. These are separate medians, so their sum can differ from the median total.

| Call | Phone to Broker | Broker to Mac | Mac work | Mac to Broker | Broker to phone |
| --- | ---: | ---: | ---: | ---: | ---: |
| Consecutive list | 21 | 30 | 21 | 22 | 34 |
| Interleaved list | 28 | 22 | 354 | 30 | 42 |
| Prompt | 25 | 26 | 42 | 24 | 27 |
| Changes | 24 | 26 | 168 | 25 | 26 |
| Send | 25 | 24 | 397 | 28 | 22 |

A repeat with HTTP status checks on December 26 gave these upper medians across four passes. Edge 16 ms, Worker 24 ms, unauthorized object read 61 ms (expected 401), authenticated object request 105 ms. The last two exercise different paths, so the difference cannot isolate the cost of persisting a box. Neither the object location nor its internal timings are known. This replaces the original controls that discarded HTTP status.

## Silent relay interruption

On December 26 the loopback tap stopped forwarding on an established relay connection, leaving both sockets open. The Mac log confirms the interruption. The phone tried a list read 2.2 s later. That first read timed out after 10,003 ms. Thirty consecutive reads timed out before the 31st succeeded, 305.6 s after the first attempt. The tap saw the Mac dial again 307.1 s after the interruption and the answer reached the phone at 307.8 s. This one controlled failure is consistent with the listener's five-minute redial interval and is a target for #1327.

An earlier attempt without a fault in the tap log was discarded. This run used the tap's local marker directly on the isolated Mac. For a new seeded pairing use MEASURE_PATH=relay and the dead mode, then match the marker on both sides with latency-report.mjs before counting recovery.

## What to investigate

1. A silent dead line cost more than five minutes on the relay. Check #1327 against the same fault before and after.
2. Board propagation dominates healthy connections on both paths. The relay median was over three seconds. Track the listener's board refresh cadence in #1802 before changing transport.
3. A cold board read and send spent about 350-400 ms on the Mac. Showing kept rows (#1326) can hide the initial wait. Confirm it independently on a device.
4. The warm direct list saved 107 ms at the median. Check reconnect behaviour (#1327) away from home before choosing new timeouts. The long read alone does not explain the delay.

## Still to measure

For a fresh measurement, build core, choose a new throwaway MESA_PROFILE and an absolute private MEASURE_DIR, and use the seed and tap commands in scripts/phone/mac-side.mjs. Set HOME="$MEASURE_DIR/home" for the Mac's Mesa commands, including pairing, status and unpairing. Use the loopback tap only for the Mac. When joining on the phone side set MEASURE_BROKER to the deployed Broker origin. Existing profile data from the earlier trial stays in its original location.

Leave #1325 open. Use a second laptop on a cellular hotspot with the Mac at home. Use only the disposable pairing, keep its files private and stop the first phone client. Run the following with core built, MESA_PROFILE set to the throwaway name and MEASURE_DIR set to its private measurement folder. On the Mac keep the loopback tap running. Copy only the measurement result back for the report.

```sh
MEASURE_PATH=relay LABEL=cellular node scripts/phone/reply-latency.mjs open calls each push big
node scripts/phone/latency-report.mjs phone-relay-cellular.json
```

Check list within 2 s, median under 500 ms, long session within 3 s and 50 calls without timeout separately. All four are unverified on cellular. Also outstanding are Tailscale, a full 150-part transfer on cellular and ten minutes of sleep each with the lid open and closed. Do not put a shared Mac to sleep during other sessions. No relay change or deployment was made.

## Watch traffic

A two-minute relay watch on December 26 included Inbox, one renewal per minute and no injected replies. The phone sent 11 messages and 15 acknowledgements, the Mac 15 messages and 11 acknowledgements. This is 52 frames into the Broker in 120 seconds. It extrapolates to 1,560 inbound WebSocket frames per hour for the pair, before reconnects. The previous trial omitted Inbox and gave 1,320.

Frames are not a billable request count. One frame per request would use 1.56% of a 100,000 request daily allowance in one hour. Actual Broker request accounting and an active hour with changing sessions still need verification.
