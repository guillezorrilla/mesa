# API Studio client coverage

Choose a client when creating a request. Save all keeps the definition, including the contract, body and initial message, in the workspace. Keep secrets out of those fields. Use Authorization with a variable and supply the value for one send. Incoming events and live messages stay in the open panel.

The protocol clients run on This Mac with literal loopback IPs, without redirects or proxies. The HTTP editor remains separate. A protocol run stops at the request timeout. Connect starts a fresh run, clears the event list and sends the saved initial message again if present. Disconnect, Cancel and leaving the request close the local process. A peer may already have acted on a message.

| Client | Local operations | Boundaries and gaps |
| --- | --- | --- |
| GraphQL | Read local introspection JSON, insert a query, send a named operation and JSON variables, inspect partial data and errors | HTTP POST. No remote schema fetch, SDL or subscriptions |
| SOAP | Send a SOAP 1.1 XML envelope with an action and show faults | No WSDL import, DTDs or SOAP 1.2 |
| gRPC | Paste one .proto contract, specify package.Service/Method and send JSON. Read protobuf responses, metadata names and status | Plaintext HTTP/2 origin, unary or server-streaming, ASCII request metadata. No imports, reflection, client streams or binary metadata input |
| SSE | Inspect event IDs, types, timestamps and retry hints. Match event names and copy the last ID for manual resume | HTTP GET. No automatic reconnection |
| WebSocket | Send text on connect or interactively, inspect ordered frames and close codes | ws:// only. No binary frames or custom handshake negotiation |
| Socket.IO | Emit a named event with one text argument and read event arrays | Socket.IO 4 over ws://, default namespace, default path /socket.io/ or explicit path. No polling, binary attachments or acknowledgements |
| MQTT | Subscribe before publishing to one exact topic and read UTF-8 messages | Anonymous mqtt://, port 1883 by default, MQTT 3.1.1 with QoS 0 and clean sessions. No wildcard subscriptions or retained sends |
| Kafka | Unavailable | No bootstrap connection, broker discovery, produce or consume |
| Other local transports | Loopback TCP through the listed protocols | No Unix socket, serial port or arbitrary process access |
| Databases | Unavailable | No database credentials, queries or writes |
| File interactions | Explicit definition imports and GraphQL schema selection. HTTP binary and multipart drafts retain file names for export | No standalone filesystem client, file upload from drafts or automatic .proto import reads |
| AI requests | The HTTP editor can start a requested agent session with selected context | No dedicated model client or automatic handoff of protocol events |
| MCP | Unavailable | No server launch, connection or tool invocation |
| Toolsets | Unavailable | No discovery, installation or execution |

## CLI

Use `mesa api schema --json` with introspection JSON on stdin. Use `mesa api protocol --json` with a JSON object containing the saved `request` and a `variables` array on stdin. WebSocket, Socket.IO and MQTT stop after the first incoming message in this mode. When publishing, MQTT waits for a non-retained message after the publish.

For interactive use, run `mesa api protocol --follow --json`. After the ready event, write the request object and variables as one JSON line. Once connected, the three message clients accept additional lines such as `{"message":"dock"}`. Expected text is a case-sensitive substring check on each received text or Socket.IO event array. A mismatch marks the event and keeps the connection open. Stop the follow process group to cancel. Message streams have a 500-message and 4 MiB limit.

## Evidence for #1882

- The named CLI case `api_protocol_clients` exercises disposable HTTP peers, a Tungstenite WebSocket server and a Tonic Health service. It checks GraphQL save and reopen, partial errors, SOAP faults, SSE delivery, delayed cancellation, WebSocket reconnect and ordering, gRPC Check and Watch, and invalid inputs.
- The desktop case matching `protocol clients` uses the shared simulated bridge. It covers editing, persistence, event rendering, failed runs, cancellation and disconnection.
- Separate loopback checks used Socket.IO 4.8.4 and Aedes 0.51.3. Each accepted two fresh connections. The client sent dock on connect and away interactively. The peers observed both messages in order and all four disconnects. Each first reply matched the expected text and each second reply failed the assertion.
- Native desktop peer runs and Kafka remain unverified. The named tests use a minimal MQTT peer for early retained messages and do not provision a Socket.IO server.
