# API Studio

Bring your Postman collections, send a request and check the answer. When a check fails, ask an agent why and start the fix in the project that holds the code. API Studio is in beta.

## Bring your requests

Open **API Studio** in the sidebar and choose **Import**. It reads Postman collections and environments, OpenAPI files, cURL commands and exports from Insomnia, Hoppscotch, Thunder Client, SoapUI, ReadyAPI and JMeter. RAML, Smithy and AsyncAPI files work too.

Review the preview before you add anything. It counts what could not come over, and credentials are cleared. Supported Postman tests become checks you can edit. Scripts never run. Choose **Save all** to keep the collection on your Mac.

To start from nothing, choose **New**. **New protocol request** covers GraphQL, gRPC, WebSocket, Socket.IO, MQTT, Kafka, SSE, SOAP and MCP.

## Send and check

Pick an environment, then **Send**. Type `{{` in a field to choose a variable such as the base address or a station ID. Requests go out from this Mac.

The tokens and passwords you type in **Authorization** are encrypted with a key in your Keychain and stay out of the library, exports and shared links. They go only to the address you typed them for.

Open **Tests** and choose **Generate tests** for suggestions from the last response and your OpenAPI file. Edit one before adding it. **Run on response** checks the answer you already have without sending again.

## Ask why it failed

Choose **Ask about response** and review what the agent will read. Recognized credentials are masked, but check the rest yourself. **Fix in code** starts a session in the project that holds the code.

When a session changes routes or an OpenAPI file, Mesa prepares the matching requests above its chat. Nothing is sent until you choose **Send**. The **Repository** tab under Tests finds the project's own tests for a request.

## Run a whole collection

Open **Collection runner**, choose the requests and add rows from a CSV, JSON or Excel file. Results show which check failed on which row. Run only the failures again, or export JUnit or HTML.

In a script, `mesa api run` reads the collection as JSON and exits with an error when a step fails. See [the API commands](/docs/cli#mesa-api-run).

## Work without the real server

Save a response as an example, then open **More API tools > Mock server** to have Mesa answer with it on your Mac. Add a delay or an error to see how your app copes.

**Capture traffic** passes your app's calls to one address you approve and turns them into requests. **Local automation** repeats a check against a mock and records when it fails or recovers.

## Share a request or a collection

**Share** makes an encrypted link to one request. Read the preview first: anyone with the link can open it until it expires or you revoke it. To hand over whole collections, choose **More API tools > Handoff** and create the file in a Git checkout. Values, hosts and credentials stay out of it.
