# API Studio client coverage

Choose a client when creating a request. Save all keeps the definition, including the contract, body and initial message, in the workspace. Keep secrets out of those fields. For GraphQL, SOAP, gRPC, SSE, MCP over HTTP, AI, WebSocket and Socket.IO, use an Authorization header with a variable and supply its value for one send. MQTT, Kafka and PostgreSQL take a username and password at the send instead of a header. Incoming events and live messages stay in the open panel.

The protocol clients run on This Mac, without redirects or proxies. A literal loopback IP connects at once. Any other host, a file, a command and any private value are confirmed for that send, by exact origin, path or command (`confirm_origin`). A private value goes to another machine only over TLS, which is always verified. Settings can ask for a private CA file at each send ([ADR-0066](adr/0066-api-studio-peers-and-local-servers.md)). The HTTP editor remains separate. A protocol run, including a whole message session, stops at the request timeout. Change it in Settings, up to 120 seconds. Connect starts a fresh run, clears the event list and sends the saved initial message again if present. Disconnect, Cancel and leaving the request close the local process. A peer may already have acted on a message.

| Client | Local operations | Boundaries and gaps |
| --- | --- | --- |
| GraphQL | Read the schema from the server or from local introspection JSON, insert a query, mutation or subscription, send a named operation and JSON variables, inspect partial data and errors | HTTP POST with JSON. A subscription uses SSE on an HTTP URL, or the graphql-transport-ws protocol on a ws:// or wss:// URL. No SDL |
| SOAP | Send a SOAP 1.1 or 1.2 XML envelope with an action and show faults | No WSDL import or DTDs |
| gRPC | List the methods by server reflection, or paste one .proto contract. Specify package.Service/Method and send JSON. Read protobuf responses, metadata names and status | HTTP/2 with or without TLS, ASCII request metadata. Unary and server streams take one JSON value. Client and bidirectional streams send up to 500 newline-delimited JSON messages then half-close. No interactive writes, .proto imports or binary metadata input |
| SSE | Inspect event IDs, types, timestamps and retry hints. Match event names and copy the last ID for manual resume | HTTP GET. No automatic reconnection |
| WebSocket | Send text or padded base64 as binary. Inspect timestamps, frame order, binary byte counts and close codes | ws:// or wss://. Binary frames show size only, even for valid UTF-8. Expected text applies to text replies. No custom handshake negotiation |
| Socket.IO | Emit a named event with one text argument and read event arrays | Socket.IO 4 over ws:// or wss://, default namespace, default path /socket.io/ or explicit path. No polling, binary attachments or acknowledgements |
| MQTT | Subscribe before publishing to one exact topic and read UTF-8 messages | mqtt:// on port 1883 or mqtts:// on 8883 by default, anonymous or with a username and password. MQTT 3.1.1 clean sessions, QoS 0, 1 or 2. Retain is opt-in and overwrites the stored message. No wildcards |
| Kafka | Append one JSON record or read 1 to 500 from a saved offset. Inspect offsets and check text or an inline payload schema | kafka:// or kafkas:// on port 9092 by default, anonymous or SASL PLAIN. Connect directly to the partition 0 leader. No broker discovery, consumer groups, offset commits, SCRAM, compression or transactions |
| Loopback TCP | Only the listed protocols | No arbitrary TCP, serial port or process access |
| Unix domain sockets | HTTP requests only: turn it on in Settings and give the socket path when sending | The path is not saved. Protocol clients cannot use a socket |
| Named pipes | Unavailable | Windows-specific, no pipe access |
| Databases | Run one statement on a SQLite file or a PostgreSQL server, and list tables with their columns | Read-only unless the request says Read and change, and the source enforces it. Up to 500 rows. Columns whose name is private are masked. Other databases are unavailable |
| CSV | Collection runner rows, and SQL on one file as the table `data` | Up to the size the client accepts for a file. Every value is text. The file is never changed |
| File interactions | Explicit definition imports and GraphQL schema selection. HTTP binary and multipart sends use explicitly selected files | No standalone filesystem client, protocol file upload or automatic .proto import reads |
| AI requests | Send one prompt to a Chat Completions compatible or an Anthropic Messages URL, whole or streamed, and read the text, the stop reason and the token counts. Ask AI can also start an agent session with selected context | One text prompt and a system prompt. No tool calls, images or conversation. The key goes in Authorization for one send. Each send may cost money |
| MCP over stdio | Start a server with `stdio:` and its command, list what it offers, call a tool, read a resource or get a prompt | The command runs without a shell and is confirmed at each send. Variables may not appear in it. It gets PATH, HOME, USER, LANG, TMPDIR and the rows of the Environment tab, and ends with the send |
| MCP over HTTP | List tools, resources, templates and prompts, call a tool, read a resource or get a prompt. Inspect the server's introduction, notices and errors | Streamable HTTP on a loopback IP. Each send opens a session, asks once and ends it. Pass `cursor` for the next page. No sampling, elicitation or older HTTP+SSE transport |
| Toolsets | Name the only tools an MCP request may list or call | Mesa refuses any other tool before asking the server. No installation of servers |

## CLI

Use `mesa api schema --json` with introspection JSON on stdin. Use `mesa api protocol --json` with a JSON object containing the saved `request` and a `variables` array on stdin. WebSocket, Socket.IO and MQTT stop after the first incoming message in this mode. When publishing, MQTT waits for a non-retained message after the publish.

For interactive use, run `mesa api protocol --follow --json`. After the ready event, write the request object and variables as one JSON line. Once connected, the three message clients accept additional lines such as `{"message":"dock"}`. Expected text is a case-sensitive substring check on each received text or Socket.IO event array. A mismatch marks the event and keeps the connection open. The desktop also counts replies that did not match once the run ends. Stop the follow process group to cancel. Message streams have a 500-message and 4 MiB limit across both directions. Binary frames count by payload size after base64 decoding.

Add `"describe": true` to ask a server what it offers instead of sending the request: GraphQL introspection, gRPC reflection, or the tables of a database. A client that needs confirmation takes `"connection": {"origin": "..."}` with the exact origin, and `credentials` or `privateCa` beside it.

```json
{"request":{"url":"sqlite:/tmp/port.db","client":{"kind":"Data","limit":50},"body":"SELECT name FROM ship"},"variables":[],"connection":{"origin":"sqlite:/tmp/port.db"}}
```

## Broker and streaming inputs

For Kafka, set the request URL to the local leader, for example `kafka://127.0.0.1:9092`. Set the request's `client` to the following object. Offsets are decimal strings so the editor can preserve 64-bit positions.

```json
{"kind":"Kafka","operation":"Consume","topic":"port","offset":"0","count":2,"expected":"dock","schema":"{\"type\":\"string\"}"}
```

Consume reads uncommitted records and discards any draft body for this send. Produce uses the request body as one JSON value and waits for the leader acknowledgement. A timeout after writing leaves the outcome uncertain. Check the topic before sending again. The [Kafka wire protocol](https://kafka.apache.org/40/design/protocol/) versions are Produce 3 and Fetch 4 with uncompressed magic 2 batches. When the broker cuts the last batch at the byte limit, Mesa keeps the complete batches and fetches again from the next offset. Only UTF-8 JSON values are inspected. Tombstones, Avro and protobuf are unsupported. The optional AsyncAPI payload schema accepts a single type per node, required property names, properties and items up to 64 KiB. Paste the payload schema alone. References and other keywords fail before connecting.

GraphQL uses `stream: true` for SSE next and complete events. A complete event ends the subscription immediately. EOF before completion fails the run. gRPC checks `expected` against compact response JSON. For WebSocket, `binary: true` applies to the initial body and subsequent messages. MQTT defaults to `qos: 0` and `retain: false`. At QoS 1 or 2, Mesa waits for the acknowledgement before publishing the next message. The CLI emits a `puback` event whose `messageSequence` identifies the sent message, even if other messages arrived first. A matching echo alone does not confirm acceptance. If disconnected before acknowledgement, check the broker before resending. Disconnecting cannot retract a retained publish.

## Evidence for #1893

- **Cancellation follow-up**. Added fixture checks for delayed SOAP cancellation, MQTT echoes before PUBACK, disconnect with PUBACK withheld, and desktop cancellation before the process ID arrives. The approved Local and Chat references are identical and show the HTTP workspace. Neither shows a protocol exchange.
- **Simulated desktop**. On the review fixes based on `2ea6c2133`, both cases in `ProtocolPanel.test.tsx` matching `protocol clients` passed with the shared fake bridge and one Vitest worker. They exercised save and reopen, partial errors, cancellation, reconnect, MQTT delivery selection, Kafka offset precision, switching operations, event clearing and hiding binary payloads from the event panel. A third case covers connecting by form submission, an edited timeout, the description and the count of failed checks. Keyboard and screen sizes were not exercised in the native app.
- **CLI fixtures**. Run `cargo test -p mesa-cli --test app api_protocol_clients` in `rust/`. The case uses disposable loopback HTTP, Tungstenite and Tonic Health peers, plus scripted Socket.IO, MQTT and Kafka wire peers. It checks GraphQL persistence, variables, partial errors, subscription completion on an open connection, premature EOF, delayed cancellation, SOAP faults, SSE event IDs, gRPC Check and Watch, invalid streaming input, ordered gRPC client and bidirectional streams through half-close, WebSocket reconnect, binary redaction and the byte limit in both directions, Socket.IO heartbeat and order, MQTT retained delivery and QoS 1, Kafka produce, fetch, assertions and cancellation. The Kafka fixture replays a produced batch with assigned offsets. It cannot prove broker interoperability.
- **Loopback peers, 2026-12-30**. The CLI rerun passed all 26 checks, including fetching a Kafka batch again after the peer cut it at the byte limit. The peers used in-memory data and scripted wire responses.
- **Hidden Mac WebView, 2026-12-30**. API Studio at `0c3cf0e50` used a test bridge to the debug CLI from `8faf2f405` (identical Rust). All eight clients reopened saved definitions, displayed real peer events, rejected invalid schemes before connecting and cancelled or disconnected. The two runs closed all 27 peer connections and terminated all 35 follow processes. Six clients sent one-use bearer headers. The editor blocked headers on MQTT and Kafka. A 680-pixel panel exercised WebSocket and Socket.IO.
- **Earlier live evidence**. The prior implementation recorded two connections each to Socket.IO 4.8.4 and Aedes 0.51.3, ordered dock and away messages, passing and failing assertions and four disconnects. Those checks predate these changes.
- **Still open**. Vendor Kafka interoperability and a keyboard walkthrough in the packaged app with the production Tauri bridge remain unverified.

## Evidence for #1882

- **CLI fixtures**. `cargo test -p mesa-cli --test app app_protocol::` runs the built CLI against peers it starts on loopback: TLS peers with a private CA for HTTPS, wss, mqtts, kafkas and gRPC, gRPC reflection, GraphQL on a socket, MQTT QoS 2, SASL PLAIN, both model APIs, a stdio MCP server, SQLite and CSV files, and a scripted PostgreSQL peer. The PostgreSQL peer speaks the wire protocol from a script, so it does not prove that a real server accepts it. The next line does.
- **Real PostgreSQL, 2026-12-30**. The debug CLI ran against PostgreSQL 17.5 on loopback with a SCRAM password. It created and filled an invented table, read two of 60 rows with the private column masked, listed tables and columns, refused a delete in a read-only request with the 60 rows still there, refused two statements in one and refused a wrong password. TLS to a real PostgreSQL server was not tried.
- **Simulated desktop**. `protocol/clients.test.tsx` covers listing tables and querying one, a streamed model reply, the command confirmation and a broker sign-in that is never saved. All Mesa answers are simulated.
