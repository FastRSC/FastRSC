#!/usr/bin/env python3
"""A stand-in website for the launcher's window, on loopback: two realms, their worlds and a user's characters, the
device sign-in, and a release folder served beside it. Nothing here is a real account.

  site.py <port> [--approve now|never] [--release-dir <dir>] [--release-delay <seconds>] [--characters <n>]

--approve now approves each device code at its first poll; never leaves it waiting, until POST /standin/approve.
--release-dir serves its files under /release/, each answered after --release-delay seconds (the splash's wait).
"""
import argparse
import json
import os
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

SESSION = "StandInSession0123456789"
NAMES = ["Wren", "Bob the Bot", "Alice", "Marrow", "Quill", "Juniper", "Osric", "Tamsin", "Fennel", "Haldor", "Ivy",
         "Kestrel", "Rook", "Sable", "Thistle", "Umber"]


def realms():
    return {"realms": [{"realm": "kimchi", "label": "Kimchi", "authenticClients": False},
                       {"realm": "radium", "label": "Radium", "authenticClients": True}]}


def worlds():
    return [{"world": 1, "realm": "kimchi", "name": "Kimchi 1", "live": True, "players": 1204, "full": False},
            {"world": 2, "realm": "kimchi", "name": "Kimchi 2", "live": True, "players": 87, "full": False},
            {"world": 3, "realm": "kimchi", "name": "Kimchi 3", "live": False, "players": None, "full": False},
            {"world": 1, "realm": "radium", "name": "Radium 1", "live": True, "players": 300, "full": True},
            {"world": 2, "realm": "radium", "name": "Radium 2", "live": True, "players": 9, "full": False}]


def me(count):
    chars = []
    for i, n in enumerate(NAMES[:count]):
        chars.append({"account": n, "realm": "kimchi", "combatLevel": 3 + i * 7, "totalLevel": 30 + i * 41,
                      "online": 2 if n == "Wren" else None})
    for n in ("Wren", "Alice", "Pike"):
        chars.append({"account": n, "realm": "radium", "combatLevel": 12, "totalLevel": 99,
                      "online": 2 if n == "Pike" else None})
    links = [{"world": w["world"], "realm": w["realm"], "link": "wss://127.0.0.1:9/ws/" + w["realm"] + "-1"}
             for w in worlds()]
    return {"user": {"name": "Wren"}, "session": {"label": "stand-in"}, "characters": chars, "worlds": links}


class State:
    approve = "now"
    approved = False
    release_dir = None
    release_delay = 0.0
    characters = 12
    codes = 0
    lock = threading.Lock()


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        sys.stderr.write("%s %s\n" % (self.command, self.path))

    def send(self, status, body, kind="application/json"):
        b = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def error(self, status, code, message):
        self.send(status, {"error": code, "message": message})

    def body(self):
        n = int(self.headers.get("Content-Length") or 0)
        return self.rfile.read(n) if n else b""

    def signed_in(self):
        return self.headers.get("Authorization", "") == "Bearer " + SESSION

    def do_GET(self):
        path = self.path.split("?", 1)[0]
        if path == "/api/site":
            return self.send(200, realms())
        if path == "/api/worlds":
            return self.send(200, worlds())
        if path == "/api/launcher/me":
            if not self.signed_in():
                return self.error(401, "unauthorized", "Sign in again.")
            return self.send(200, me(State.characters))
        if path == "/link":
            return self.send(200, b"<!doctype html><title>Link</title><p>Stand-in link page.", "text/html")
        if path.startswith("/release/") and State.release_dir:
            name = os.path.basename(path)
            f = os.path.join(State.release_dir, name)
            if os.path.isfile(f):
                time.sleep(State.release_delay)
                with open(f, "rb") as h:
                    return self.send(200, h.read(), "application/octet-stream")
        return self.error(404, "not_found", "no such route")

    def do_POST(self):
        path = self.path.split("?", 1)[0]
        self.body()
        if path == "/api/launcher/device":
            with State.lock:
                State.codes += 1
                n = State.codes
            code = "KQ7M-%04d" % (3920 + n) if n > 1 else "KQ7M-3XWP"
            return self.send(200, {"deviceCode": "dc%d" % n, "userCode": code, "interval": 1, "expiresIn": 600})
        if path == "/api/launcher/token":
            if State.approve == "now" or State.approved:
                return self.send(200, {"token": SESSION, "session": {"label": "stand-in"}})
            return self.error(400, "authorization_pending", "Waiting for approval.")
        if path == "/api/launcher/label":
            return self.send(200, {"label": "stand-in"})
        if path == "/api/launcher/signout":
            State.approved = False
            return self.send(200, {})
        if path == "/standin/approve":
            State.approved = True
            return self.send(200, {})
        return self.error(404, "not_found", "no such route")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("port", type=int)
    ap.add_argument("--approve", choices=["now", "never"], default="now")
    ap.add_argument("--release-dir")
    ap.add_argument("--release-delay", type=float, default=0.0)
    ap.add_argument("--characters", type=int, default=12)
    a = ap.parse_args()
    State.approve = a.approve
    State.release_dir = a.release_dir
    State.release_delay = a.release_delay
    State.characters = max(0, min(len(NAMES), a.characters))
    s = ThreadingHTTPServer(("127.0.0.1", a.port), Handler)
    print("stand-in site http://127.0.0.1:%d" % a.port, flush=True)
    s.serve_forever()


if __name__ == "__main__":
    main()
