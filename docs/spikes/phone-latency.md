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

Check list within 2 s, median under 500 ms, long session within 3 s and 50 calls without timeout separately. All four are unverified on cellular. Also outstanding are Tailscale, a full 150-part transfer and ten minutes of sleep each with the lid open and closed. Do not put a shared Mac to sleep during other sessions. No relay change or deployment was made.

## Watch traffic

A two-minute relay watch on December 26 included Inbox, one renewal per minute and no injected replies. The phone sent 11 messages and 15 acknowledgements, the Mac 15 messages and 11 acknowledgements. This is 52 frames into the Broker in 120 seconds. It extrapolates to 1,560 inbound WebSocket frames per hour for the pair, before reconnects. The previous trial omitted Inbox and gave 1,320.

Frames are not a billable request count. One frame per request would use 1.56% of a 100,000 request daily allowance in one hour. Actual Broker request accounting and an active hour with changing sessions still need verification.
