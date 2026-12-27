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

## Relay breakdown

Estimated medians to first answer frame, in ms. The tap pairs a request and reply by sequence and estimates clock offsets using the fastest trip. The inbound hops include Broker work. These are separate medians, so their sum can differ from the median total.

| Call | Phone to Broker | Broker to Mac | Mac work | Mac to Broker | Broker to phone | Remaining parts |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Consecutive list | 21 | 30 | 21 | 22 | 34 | 0 |
| Interleaved list | 28 | 22 | 354 | 30 | 42 | 0 |
| Short | 29 | 20 | 21 | 32 | 26 | 5 |
| Long | 27 | 24 | 21 | 31 | 29 | 5 |
| Prompt | 25 | 26 | 42 | 24 | 27 | 0 |
| Changes | 24 | 26 | 168 | 25 | 26 | 0 |
| Send | 25 | 24 | 397 | 28 | 22 | 0 |

An HTTP control saw 9 ms to the edge, 15 to the Worker, 70 for a read-only object request and 69 with a write. The preceding run saw 13, 17, 57 and 74 ms. This cannot isolate the cost of persisting a box. Neither the object location nor its internal timings are known.

## What to investigate

1. Board propagation dominates both paths. The relay median was over three seconds. Track the listener's board refresh cadence in #1802 before changing transport.
2. A cold board read and send spent about 350-400 ms on the Mac. Showing kept rows (#1326) can hide the initial wait. Confirm it independently on a device.
3. The warm direct list saved 107 ms at the median. Check reconnect behaviour (#1327) away from home before choosing new timeouts. The long read alone does not explain the delay.

## Still to measure

Leave #1325 open. Use a second laptop on a cellular hotspot with the Mac at home. Use only the disposable pairing, keep its files private and stop the first phone client. Run the following with core built, MESA_PROFILE set to the throwaway name and MEASURE_DIR set to its private measurement folder. On the Mac keep the loopback tap running. Copy only the measurement result back for the report.

```sh
MEASURE_PATH=relay LABEL=cellular node scripts/phone/reply-latency.mjs open calls each push big
node scripts/phone/latency-report.mjs phone-relay-cellular.json
```

Check list within 2 s, median under 500 ms, long session within 3 s and 50 calls without timeout separately. All four are unverified on cellular. Also outstanding are Tailscale, a full 150-part transfer, the dead socket probe, and ten minutes of sleep each with the lid open and closed. Do not put a shared Mac to sleep during other sessions. No relay change or deployment was made.

## Watch traffic

A separate two-minute relay watch on December 26, with one renewal per minute and no injected replies, recorded 9 sends and 13 acknowledgements from the phone and 13 sends and 9 acknowledgements from the Mac. That extrapolates to 1,320 inbound WebSocket frames per hour for the pair, before reconnects. The original summary counted the watch interval as a failed call because it had no duration field. The frame log covers 120 seconds and the script now reports the interval separately.

Frames are not a billable request count. One frame per request would use 1.32% of a 100,000 request daily allowance in one hour. Actual Broker request accounting and an active hour with changing sessions still need verification.
