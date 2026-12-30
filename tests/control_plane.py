#!/usr/bin/env python3
"""A stand-in for OpenAI's tunnel service, for trying the app without an account.

    tests/control_plane.py 8790

It knows every tunnel ID that does not start with `tunnel_unknown`, and takes every key
but `sk-refused`. Asked at /ctl it changes how it behaves:

    /ctl?refuse=1      every key is refused, 0 for none
    /ctl?ask=<tunnel>  sends the tunnel an MCP `initialize`
    /ctl?kill=<alias>  ends the tunnel client that runs it, as a crash would
    /ctl               says what each tunnel did
"""
import json, os, signal, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit

LOCK = threading.Condition()
STATE = {"refuse": False}
QUEUE, SEEN = {}, {}
WAIT = 20


def process(alias):
    with open(os.path.join(os.environ["TUNNEL_CLIENT_STATE_DIR"], "processes.yaml")) as file:
        found = json.load(file)
    found = found.get("processes", found)
    found = found if isinstance(found, list) else [{"alias": k, **v} for k, v in found.items()]
    return next(p["pid"] for p in found if p.get("alias") == alias)


def initialize():
    call = {"jsonrpc": "2.0", "id": "1", "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "control-plane", "version": "1"}}}
    name = f"r{time.time_ns()}"
    return {"request_id": name, "shard_token": name, "command_type": "jsonrpc", "channel": "main",
            "created_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "jsonrpc": call,
            "headers": {}}


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def answer(self, status, body):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def handle_any(self):
        url = urlsplit(self.path)
        body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        if url.path == "/ctl":
            return self.control(parse_qs(url.query))
        parts = url.path.strip("/").split("/")
        if parts[:2] != ["v1", "tunnels"] or len(parts) < 3:
            return self.answer(404, {"error": {"message": "not found"}})
        tunnel = parts[2]
        seen = SEEN.setdefault(tunnel, {"polls": 0, "answers": [], "now": 0, "most": 0})
        key = (self.headers.get("Authorization") or "").removeprefix("Bearer ").strip()
        if STATE["refuse"] or not key or key == "sk-refused":
            return self.answer(401, {"error": {"message": "Incorrect API key provided"}})
        if not tunnel.startswith("tunnel_") or "unknown" in tunnel:
            return self.answer(404, {"error": {"message": "Tunnel not found"}})
        if parts[-1] == "poll":
            return self.poll(tunnel, seen)
        if parts[-1] == "response":
            seen["answers"].append(json.loads(body or b"{}"))
            return self.answer(200, {"status": "ok"})
        self.answer(200, {"id": tunnel, "name": tunnel, "description": "",
                          "organization_ids": ["org-one"], "workspace_ids": ["ws-one"]})

    do_GET = do_POST = handle_any

    def poll(self, tunnel, seen):
        with LOCK:
            seen["polls"] += 1
            seen["now"] += 1
            seen["most"] = max(seen["most"], seen["now"])
            until = time.time() + WAIT
            while not QUEUE.get(tunnel) and not STATE["refuse"] and time.time() < until:
                LOCK.wait(until - time.time())
            commands = QUEUE.pop(tunnel, [])
            seen["now"] -= 1
        try:
            self.answer(200, {"commands": commands})
        except (BrokenPipeError, ConnectionResetError):
            pass

    def control(self, ask):
        with LOCK:
            if "refuse" in ask:
                STATE["refuse"] = ask["refuse"][0] == "1"
            for tunnel in ask.get("ask", []):
                QUEUE.setdefault(tunnel, []).append(initialize())
            LOCK.notify_all()
        for alias in ask.get("kill", []):
            os.kill(process(alias), signal.SIGKILL)
        self.answer(200, {**STATE, "tunnels": SEEN})


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8790
    server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    server.daemon_threads = True
    print(f"http://127.0.0.1:{port}", flush=True)
    server.serve_forever()
