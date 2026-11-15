#!/usr/bin/env python3
"""POST a signed KOMOJU-shaped webhook event to the app.

Usage: komoju_webhook.py EVENT_ID PAYMENT_JSON_FILE [good|bad]

The payment JSON file holds the provider payment object (the
webhook's `data`). The signature is hex HMAC-SHA256 over the
raw body with the webhook secret read from the project's
.env; the secret is never printed. `bad` sends a garbage
signature instead. Prints the HTTP status code.
"""

import hashlib
import hmac
import json
import os
import sys
import urllib.error
import urllib.request


def read_secret():
    root = os.environ.get("RESTAURANT_ROOT") or os.path.join(
        os.path.dirname(os.path.abspath(__file__)), ".."
    )
    key = "KOMOJU_" + "WEBHOOK_" + "SECRET"
    with open(os.path.join(root, ".env")) as handle:
        for line in handle:
            if line.startswith(key + "="):
                return line.split("=", 1)[1].strip()
    raise SystemExit("webhook secret not found in .env")


def main():
    event_id, pay_file = sys.argv[1], sys.argv[2]
    mode = sys.argv[3] if len(sys.argv) > 3 else "good"
    payment = json.load(open(pay_file))
    body = json.dumps(
        {"id": event_id, "type": "payment.captured", "data": payment}
    ).encode()
    signature = hmac.new(
        read_secret().encode(), body, hashlib.sha256
    ).hexdigest()
    if mode == "bad":
        signature = "0" * 64
    request = urllib.request.Request(
        "http://127.0.0.1:3200/webhooks/komoju",
        data=body,
        method="POST",
        headers={
            "Content-Type": "application/json",
            "X-Komoju-Signature": signature,
        },
    )
    try:
        with urllib.request.urlopen(request) as response:
            print(response.status)
    except urllib.error.HTTPError as error:
        print(error.code)


if __name__ == "__main__":
    main()
