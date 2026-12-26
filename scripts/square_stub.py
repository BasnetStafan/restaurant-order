#!/usr/bin/env python3
"""A fake Square for the test suites (WORKBOOK_SQUARE_PAYMENTS).

Implements just the Terminal checkout + Refunds surface the
app calls, plus control endpoints the suite drives: complete
or fail a checkout (with or without a properly signed
webhook), rewrite a checkout's amount, re-send a webhook
with a fixed event id (the replay probe), and set refund
accept/reject. State is in memory; restarting resets it.

Usage: square_stub.py [signature-key] [port]
"""

import base64
import hashlib
import hmac
import json
import sys
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

SIG_KEY = sys.argv[1] if len(sys.argv) > 1 else "stub-sig-key"
PORT = int(sys.argv[2]) if len(sys.argv) > 2 else 8931
PREFIX = sys.argv[3] if len(sys.argv) > 3 else "stub"

checkouts = {}  # id -> {id, status, amount, payment_id}
refunds = {}  # id -> {id, status, payment_id, amount}
refund_mode = {"mode": "ok"}
webhook_url = {"url": None}
counters = {"chk": 0, "ref": 0, "evt": 0}


def checkout_json(c):
    obj = {
        "id": c["id"],
        "status": c["status"],
        "amount_money": {"amount": c["amount"], "currency": "JPY"},
        "device_id": "stub-device",
    }
    if c.get("payment_id"):
        obj["payment_ids"] = [c["payment_id"]]
    return {"checkout": obj}


def send_webhook(checkout, event_id=None):
    url = webhook_url["url"]
    if not url:
        return
    if event_id is None:
        counters["evt"] += 1
        event_id = f"{PREFIX}-evt-{counters['evt']}"
    body = json.dumps(
        {
            "merchant_id": "stub-merchant",
            "type": "terminal.checkout.updated",
            "event_id": event_id,
            "data": {
                "type": "terminal.checkout",
                "id": checkout["id"],
                "object": {"checkout": checkout_json(checkout)["checkout"]},
            },
        }
    ).encode()
    sig = base64.b64encode(
        hmac.new(SIG_KEY.encode(), url.encode() + body, hashlib.sha256).digest()
    ).decode()
    req = urllib.request.Request(
        url,
        data=body,
        headers={
            "Content-Type": "application/json",
            "x-square-hmacsha256-signature": sig,
        },
    )
    try:
        urllib.request.urlopen(req, timeout=5).read()
    except Exception as e:  # the suite asserts on app state, not on us
        print(f"webhook send failed: {e}", flush=True)


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _json(self, code, obj):
        data = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def _body(self):
        n = int(self.headers.get("Content-Length") or 0)
        return json.loads(self.rfile.read(n) or b"{}")

    def do_POST(self):
        parts = [p for p in self.path.split("/") if p]
        parts = [p.split("?")[0] for p in parts]
        if parts == ["v2", "terminals", "checkouts"]:
            body = self._body()
            counters["chk"] += 1
            cid = f"{PREFIX}-chk-{counters['chk']}"
            checkouts[cid] = {
                "id": cid,
                "status": "IN_PROGRESS",
                "amount": body["checkout"]["amount_money"]["amount"],
                "payment_id": None,
            }
            return self._json(200, checkout_json(checkouts[cid]))
        if (
            len(parts) == 5
            and parts[:3] == ["v2", "terminals", "checkouts"]
            and parts[4] == "cancel"
        ):
            c = checkouts.get(parts[3])
            if not c:
                return self._json(404, {"errors": [{"code": "NOT_FOUND"}]})
            c["status"] = "CANCELED"
            return self._json(200, checkout_json(c))
        if parts == ["v2", "refunds"]:
            if refund_mode["mode"] == "reject":
                return self._json(
                    400,
                    {"errors": [{"code": "BAD_REQUEST", "detail": "stub rejects"}]},
                )
            body = self._body()
            counters["ref"] += 1
            rid = f"{PREFIX}-ref-{counters['ref']}"
            refunds[rid] = {
                "id": rid,
                "status": "PENDING",
                "payment_id": body.get("payment_id"),
                "amount": body["amount_money"]["amount"],
            }
            return self._json(200, {"refund": refunds[rid]})
        if parts[:1] == ["_control"]:
            return self._control(parts[1:])
        return self._json(404, {"errors": [{"code": "NOT_FOUND"}]})

    def do_GET(self):
        parts = [p.split("?")[0] for p in self.path.split("/") if p]
        if len(parts) == 4 and parts[:3] == ["v2", "terminals", "checkouts"]:
            c = checkouts.get(parts[3])
            if not c:
                return self._json(404, {"errors": [{"code": "NOT_FOUND"}]})
            return self._json(200, checkout_json(c))
        if parts == ["_control", "state"]:
            return self._json(200, {"checkouts": checkouts, "refunds": refunds})
        return self._json(404, {"errors": [{"code": "NOT_FOUND"}]})

    def _control(self, parts):
        if parts[0] == "webhook_url":
            webhook_url["url"] = self._body().get("url")
            return self._json(200, {"ok": True})
        if parts[0] == "refund_mode":
            refund_mode["mode"] = parts[1]
            return self._json(200, {"ok": True})
        c = checkouts.get(parts[1]) if len(parts) > 1 else None
        if not c:
            return self._json(404, {"ok": False})
        if parts[0] == "complete":
            c["status"] = "COMPLETED"
            c["payment_id"] = f"{PREFIX}-pay-{c['id'].split('-')[-1]}"
            if "webhook=0" not in self.path:
                send_webhook(c)
            return self._json(200, {"ok": True})
        if parts[0] == "replay":
            # The same fixed event id every time: the app's
            # dedupe ledger must swallow the second delivery.
            send_webhook(c, event_id=f"{PREFIX}-evt-replay")
            return self._json(200, {"ok": True})
        if parts[0] == "fail":
            c["status"] = "FAILED"
            return self._json(200, {"ok": True})
        if parts[0] == "amount":
            c["amount"] = int(parts[2])
            return self._json(200, {"ok": True})
        return self._json(404, {"ok": False})


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
