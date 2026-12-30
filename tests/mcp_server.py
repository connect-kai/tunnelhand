#!/usr/bin/env python3
"""The smallest MCP server: it speaks over standard input, or over HTTP when it is given a port."""
import json, os, sys


def answer(call):
    if "id" not in call:
        return None
    if call.get("method") == "initialize":
        result = {"protocolVersion": call["params"]["protocolVersion"], "capabilities": {"tools": {}},
                  "serverInfo": {"name": os.environ.get("SERVER_NAME", "example-server"), "version": "1"}}
    elif call.get("method") == "tools/list":
        result = {"tools": []}
    else:
        return {"jsonrpc": "2.0", "id": call["id"], "error": {"code": -32601, "message": "unknown"}}
    return {"jsonrpc": "2.0", "id": call["id"], "result": result}


def serve(port):
    from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_GET(self):
            self.send_response(405 if self.path == "/mcp" else 404)
            self.send_header("Content-Length", "2")
            self.end_headers()
            self.wfile.write(b"{}")

        def do_POST(self):
            body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
            said = answer(json.loads(body)) if body else None
            data = json.dumps(said).encode() if said else b""
            self.send_response(200 if said else 202)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()


if len(sys.argv) > 1 and sys.argv[1].isdigit():
    serve(int(sys.argv[1]))
for line in sys.stdin:
    said = answer(json.loads(line))
    if said:
        print(json.dumps(said), flush=True)
