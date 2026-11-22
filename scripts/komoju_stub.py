#!/usr/bin/env python3
"""A local stand-in for the KOMOJU API, for the T1 suites
(test_billing.sh, test_takeout.sh).

Not a KOMOJU simulator for production use — just the slice
of the Sessions surface this app's client calls, so the
payment suites can run hermetically: the app is started
with KOMOJU_API_BASE_URL pointing here, session creation
and the return-page re-check (GET session) resolve against
this stub, and captures are driven by the suite flipping a
payment's state, exactly the HTTP-boundary replacement the
QA battery used. Provider truth (a human completing the
hosted page, real webhook delivery) stays a manual workbook
item; this stub never claims it.

  POST /api/v1/sessions            mint a session + payment
                                   (payment born "pending")
  GET  /api/v1/sessions/{id}       session with its payment
  GET  /pay/{session_id}           minimal hosted-page stub
  POST /__capture/{payment_id}     flip a payment to captured
  POST /__capture_mismatch/{id}    flip to captured with the
                                   total raised by 100 yen
  POST /__fail/{payment_id}        flip a payment to failed
  GET  /__sessions                 how many sessions minted
  POST /__reset                    forget everything

State is in memory only; restart resets the world.

Environment:
  KOMOJU_STUB_PORT   listen port (default 18098)
"""

import json
import os
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT = int(os.environ.get("KOMOJU_STUB_PORT", "18098"))

_lock = threading.Lock()
_sessions = {}   # session_id -> payment dict
_payments = {}   # payment_id -> payment dict
_counter = [0]


def _new_payment(amount, external_order_num):
    _counter[0] += 1
    n = _counter[0]
    payment = {
        "id": f"stubpay_{n}",
        "status": "pending",
        "total": amount,
        "amount": amount,
        "external_order_num": external_order_num,
        "session_id": f"stubses_{n}",
    }
    _payments[payment["id"]] = payment
    _sessions[payment["session_id"]] = payment
    return payment


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):  # keep the suite log clean
        pass

    def _json(self, code, obj):
        body = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length) if length else b""
        if self.path == "/api/v1/sessions":
            try:
                body = json.loads(raw or b"{}")
            except ValueError:
                return self._json(400, {"message": "bad json"})
            amount = body.get("amount", 0)
            ext = (body.get("payment_data") or {}).get("external_order_num")
            with _lock:
                payment = _new_payment(amount, ext)
            return self._json(201, {
                "id": payment["session_id"],
                "session_url": f"http://127.0.0.1:{PORT}/pay/{payment['session_id']}",
            })
        if self.path == "/__reset":
            with _lock:
                _sessions.clear()
                _payments.clear()
                _counter[0] = 0
            return self._json(200, {"ok": True})
        for prefix, mode in (("/__capture_mismatch/", "mismatch"),
                             ("/__capture/", "capture"),
                             ("/__fail/", "fail")):
            if self.path.startswith(prefix):
                payment_id = self.path[len(prefix):]
                with _lock:
                    payment = _payments.get(payment_id)
                    if payment is None:
                        return self._json(404, {"message": "no such payment"})
                    if mode == "capture":
                        payment["status"] = "captured"
                    elif mode == "mismatch":
                        payment["status"] = "captured"
                        payment["total"] = payment["total"] + 100
                        payment["amount"] = payment["amount"] + 100
                    else:
                        payment["status"] = "failed"
                return self._json(200, {"ok": True})
        return self._json(404, {"message": "not found"})

    def do_GET(self):
        if self.path.startswith("/api/v1/sessions/"):
            session_id = self.path.rsplit("/", 1)[-1]
            with _lock:
                payment = _sessions.get(session_id)
                if payment is None:
                    return self._json(404, {"message": "no such session"})
                status = "completed" if payment["status"] == "captured" else "pending"
                return self._json(200, {
                    "id": session_id,
                    "status": status,
                    "session_url": f"http://127.0.0.1:{PORT}/pay/{session_id}",
                    "payment": dict(payment),
                })
        if self.path.startswith("/pay/"):
            body = b"<html><body>stub hosted page</body></html>"
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path == "/__sessions":
            with _lock:
                return self._json(200, {"count": len(_sessions)})
        return self._json(404, {"message": "not found"})


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
