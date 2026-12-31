# API Studio client coverage

Choose a client when creating a request. Save all keeps the definition, including the contract, body and initial message, in the workspace. Keep secrets out of those fields. For GraphQL, SOAP, gRPC, SSE, MCP, WebSocket and Socket.IO, use an Authorization header with a variable and supply its value for one send. MQTT and Kafka require anonymous connections without headers. Incoming events and live messages stay in the open panel.

The protocol clients run on This Mac with literal loopback IPs, without redirects or proxies. The HTTP editor remains separate. A protocol run, including a whole message session, stops at the request timeout. Change it in Settings, up to 120 seconds. Connect starts a fresh run, clears the event list and sends the saved initial message again if present. Disconnect, Cancel and leaving the request close the local process. A peer may already have acted on a message.

| Client | Local operations | Boundaries and gaps |
| --- | --- | --- |
| GraphQL | Read local introspection JSON, insert a query, mutation or subscription, send a named operation and JSON variables, inspect partial data and errors | HTTP POST with JSON or a distinct SSE connection per subscription. No remote schema fetch, SDL or WebSocket subscriptions |
| SOAP | Send a SOAP 1.1 or 1.2 XML envelope with an action and show faults | No WSDL import or DTDs |
| gRPC | Paste one .proto contract, specify package.Service/Method and send JSON. Read protobuf responses, metadata names and status | Plaintext HTTP/2, ASCII request metadata. Unary and server streams take one JSON value. Client and bidirectional streams send up to 500 newline-delimited JSON messages then half-close. No interactive writes, imports, reflection or binary metadata input |
| SSE | Inspect event IDs, types, timestamps and retry hints. Match event names and copy the last ID for manual resume | HTTP GET. No automatic reconnection |
| WebSocket | Send text or padded base64 as binary. Inspect timestamps, frame order, binary byte counts and close codes | ws:// only. Binary frames show size only, even for valid UTF-8. Expected text applies to text replies. No custom handshake negotiation |
| Socket.IO | Emit a named event with one text argument and read event arrays | Socket.IO 4 over ws://, default namespace, default path /socket.io/ or explicit path. No polling, binary attachments or acknowledgements |
| MQTT | Subscribe before publishing to one exact topic and read UTF-8 messages | Anonymous mqtt:// on port 1883 by default. MQTT 3.1.1 clean sessions, QoS 0 or 1. Retain is opt-in and overwrites the stored message. No wildcards or QoS 2 |
| Kafka | Append one JSON record or read 1 to 500 from a saved offset. Inspect offsets and check text or an inline payload schema | Anonymous kafka:// on port 9092 by default. Connect directly to the partition 0 leader. No broker discovery, consumer groups, offset commits, TLS, SASL, compression or transactions |
| Loopback TCP | Only the listed protocols | No arbitrary TCP, serial port or process access |
| Unix domain sockets | HTTP requests only: turn it on in Settings and give the socket path when sending | The path is not saved. Protocol clients cannot use a socket |
| Named pipes | Unavailable | Windows-specific, no pipe access |
| Databases | Unavailable | No database credentials, schema reads, SQL queries or writes. No read-only SQL mode |
| CSV | Collection runner rows | Supplied data only. No standalone file browsing or CSV query client |
| File interactions | Explicit definition imports and GraphQL schema selection. HTTP binary and multipart sends use explicitly selected files | No standalone filesystem client, protocol file upload or automatic .proto import reads |
| AI requests | Ask AI can start a requested agent session with selected context | No dedicated model client, model credentials or automatic handoff of protocol events |
| MCP over stdio | Unavailable | No process launch or tool invocation |
| MCP over HTTP | List tools, resources, templates and prompts, call a tool, read a resource or get a prompt. Inspect the server's introduction, notices and errors | Streamable HTTP on a loopback IP. Each send opens a session, asks once and ends it. Pass `cursor` for the next page. No sampling, elicitation or older HTTP+SSE transport |
| Toolsets | Unavailable | No discovery, installation or execution |

## CLI

Use `mesa api schema --json` with introspection JSON on stdin. Use `mesa api protocol --json` with a JSON object containing the saved `request` and a `variables` array on stdin. WebSocket, Socket.IO and MQTT stop after the first incoming message in this mode. When publishing, MQTT waits for a non-retained message after the publish.

For interactive use, run `mesa api protocol --follow --json`. After the ready event, write the request object and variables as one JSON line. Once connected, the three message clients accept additional lines such as `{"message":"dock"}`. Expected text is a case-sensitive substring check on each received text or Socket.IO event array. A mismatch marks the event and keeps the connection open. The desktop also counts replies that did not match once the run ends. Stop the follow process group to cancel. Message streams have a 500-message and 4 MiB limit across both directions. Binary frames count by payload size after base64 decoding.

## Broker and streaming inputs

For Kafka, set the request URL to the local leader, for example `kafka://127.0.0.1:9092`. Set the request's `client` to the following object. Offsets are decimal strings so the editor can preserve 64-bit positions.

```json
{"kind":"Kafka","operation":"Consume","topic":"port","offset":"0","count":2,"expected":"dock","schema":"{\"type\":\"string\"}"}
```

Consume reads uncommitted records and discards any draft body for this send. Produce uses the request body as one JSON value and waits for the leader acknowledgement. A timeout after writing leaves the outcome uncertain. Check the topic before sending again. The [Kafka wire protocol](https://kafka.apache.org/40/design/protocol/) versions are Produce 3 and Fetch 4 with uncompressed magic 2 batches. When the broker cuts the last batch at the byte limit, Mesa keeps the complete batches and fetches again from the next offset. Only UTF-8 JSON values are inspected. Tombstones, Avro and protobuf are unsupported. The optional AsyncAPI payload schema accepts a single type per node, required property names, properties and items up to 64 KiB. Paste the payload schema alone. References and other keywords fail before connecting.

GraphQL uses `stream: true` for SSE next and complete events. A complete event ends the subscription immediately. EOF before completion fails the run. gRPC checks `expected` against compact response JSON. For WebSocket, `binary: true` applies to the initial body and subsequent messages. MQTT defaults to `qos: 0` and `retain: false`. At QoS 1, Mesa waits for PUBACK before publishing the next message. The CLI emits a `puback` event whose `messageSequence` identifies the sent message, even if other messages arrived first. A matching echo alone does not confirm acceptance. If disconnected before acknowledgement, check the broker before resending. Disconnecting cannot retract a retained publish.

## Evidence for #1893

- **Cancellation follow-up**. Added fixture checks for delayed SOAP cancellation, MQTT echoes before PUBACK, disconnect with PUBACK withheld, and desktop cancellation before the process ID arrives. The approved Local and Chat references are identical and show the HTTP workspace. Neither shows a protocol exchange.
- **Simulated desktop**. On the review fixes based on `2ea6c2133`, both cases in `ProtocolPanel.test.tsx` matching `protocol clients` passed with the shared fake bridge and one Vitest worker. They exercised save and reopen, partial errors, cancellation, reconnect, MQTT delivery selection, Kafka offset precision, switching operations, event clearing and hiding binary payloads from the event panel. A third case covers connecting by form submission, an edited timeout, the description and the count of failed checks. Keyboard and screen sizes were not exercised in the native app.
- **CLI fixtures**. Run `cargo test -p mesa-cli --test app api_protocol_clients` in `rust/`. The case uses disposable loopback HTTP, Tungstenite and Tonic Health peers, plus scripted Socket.IO, MQTT and Kafka wire peers. It checks GraphQL persistence, variables, partial errors, subscription completion on an open connection, premature EOF, delayed cancellation, SOAP faults, SSE event IDs, gRPC Check and Watch, invalid streaming input, ordered gRPC client and bidirectional streams through half-close, WebSocket reconnect, binary redaction and the byte limit in both directions, Socket.IO heartbeat and order, MQTT retained delivery and QoS 1, Kafka produce, fetch, assertions and cancellation. The Kafka fixture replays a produced batch with assigned offsets. It cannot prove broker interoperability.
- **Loopback peers, 2026-12-30**. The CLI rerun passed all 26 checks, including fetching a Kafka batch again after the peer cut it at the byte limit. The peers used in-memory data and scripted wire responses.
- **Hidden Mac WebView, 2026-12-30**. API Studio at `0c3cf0e50` used a test bridge to the debug CLI from `8faf2f405` (identical Rust). All eight clients reopened saved definitions, displayed real peer events, rejected invalid schemes before connecting and cancelled or disconnected. The two runs closed all 27 peer connections and terminated all 35 follow processes. Six clients sent one-use bearer headers. The editor blocked headers on MQTT and Kafka. A 680-pixel panel exercised WebSocket and Socket.IO.
- **Earlier live evidence**. The prior implementation recorded two connections each to Socket.IO 4.8.4 and Aedes 0.51.3, ordered dock and away messages, passing and failing assertions and four disconnects. Those checks predate these changes.
- **Still open**. Vendor Kafka interoperability and a keyboard walkthrough in the packaged app with the production Tauri bridge remain unverified.
