"""An invented service for the example. It listens on a free loopback port and prints it."""
import http.server
import json


class Harbor(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def answer(self):
        self.rfile.read(int(self.headers.get("content-length") or 0))
        ship = {"id": 7, "name": "Kelp", "weight": 42, "crew": ["a", "b"], "state": "docked"}
        body = json.dumps(ship).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    do_GET = do_POST = answer


server = http.server.HTTPServer(("127.0.0.1", 0), Harbor)
print(server.server_port, flush=True)
server.serve_forever()
