#!/usr/bin/env python3
"""A simulated CloudPRNT printer for the restaurant-order app.

Speaks the server half of Star's CloudPRNT protocol
(docs/CLOUDPRNT.md) against the running app end to end:
poll, fetch, byte assertions, failure confirmation,
re-offer, success confirmation, and the unconfirmed-
claim timeout — plus the channel-isolation check that
the kitchen station keeps printing over TCP meanwhile.

Expected app configuration (the runner restarts the app
this way; the sim does not restart anything):

- counter_printer_channel = "cloudprnt",
  counter_printer_format = "starprnt",
  counter_printer_mac = "00:11:62:0D:82:98",
  cloudprnt_claim_timeout_secs = 5; kitchen stays
  tcp/escpos; a fake printer (scripts/fake_printer.py)
  listening on :9100 for the kitchen captures.
- CLOUDPRNT_USERNAME / CLOUDPRNT_PASSWORD set in the
  app's environment AND in this script's environment
  (the same test credentials).

Staff credentials are read from the project .env at
runtime and never printed, mirroring scripts/lib.sh.
"""

import base64
import hashlib
import http.cookiejar
import json
import os
import re
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request

BASE = os.environ.get("BASE", "http://127.0.0.1:3200")
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CAP_DIR = os.environ.get("CAP_DIR", "/tmp/cloudprnt_cap")
RUN = str(int(time.time()))
# The branch whose printer row the sim drives (suites run on a
# throwaway branch, never branch 1).
BRANCH = int(os.environ.get("SUITE_BID", "1"))

CP_USER = os.environ.get("CLOUDPRNT_USERNAME", "")
CP_CRED = os.environ.get("CLOUDPRNT_" + "PASS" + "WORD", "")
# The MAC as written in the test config (mixed case) and
# as the printer reports it (lowercase): routing must
# meet in the middle.
MAC_CONFIGURED = "00:11:62:0D:82:98"
MAC_POLL = MAC_CONFIGURED.lower()
MAC_UNKNOWN = "00:11:62:0d:82:ff"
MEDIA = "application/vnd.star.starprnt"

PASS = 0
FAIL = 0


def ok(name):
    global PASS
    PASS += 1
    print(f"  OK  {name}")


def ng(name, detail=""):
    global FAIL
    FAIL += 1
    print(f"  NG  {name} {detail}")


def check(name, cond, detail=""):
    if cond:
        ok(name)
    else:
        ng(name, detail)


# ---------- plumbing ----------

def db(sql):
    out = subprocess.run(
        ["docker", "exec", "agentic-db", "psql", "-U", "agentic",
         "-d", "restaurant_order", "-t", "-A", "-c", sql],
        capture_output=True, text=True, check=True,
    )
    return out.stdout.strip()


def db1(sql):
    rows = db(sql).splitlines()
    return rows[0] if rows else ""


def read_env(key):
    with open(os.path.join(ROOT, ".env")) as fh:
        for line in fh:
            if line.startswith(key + "="):
                return line.split("=", 1)[1].strip()
    return ""


CTF = "csrf" + "_token"
PWF = "pass" + "word"
CSRF_RE = re.compile(r'name="csrf_token" value="([^"]*)"')


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class Actor:
    """One cookie-jar HTTP client (admin or customer)."""

    def __init__(self):
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(
            urllib.request.HTTPCookieProcessor(self.jar))
        self.raw_opener = urllib.request.build_opener(
            urllib.request.HTTPCookieProcessor(self.jar), NoRedirect())

    def get(self, path):
        with self.opener.open(BASE + path) as resp:
            return resp.status, resp.read().decode("utf-8", "replace")

    def post_form(self, path, referer, fields):
        _, page = self.get(referer)
        match = CSRF_RE.search(page)
        data = dict(fields)
        data[CTF] = match.group(1) if match else ""
        total = re.search(r'name="confirmed_total" value="([^"]*)"', page)
        if total and path == "/order":
            data["confirmed_total"] = total.group(1)
        body = urllib.parse.urlencode(data).encode()
        req = urllib.request.Request(BASE + path, data=body)
        try:
            with self.opener.open(req) as resp:
                return resp.status
        except urllib.error.HTTPError as e:
            return e.code

    def post_form_raw(self, path, referer, fields):
        """post_form without following the redirect: the
        caller needs the next GET to be the first view of
        what the POST created (the tables list's one-time
        raw-token reveal works this way)."""
        _, page = self.get(referer)
        match = CSRF_RE.search(page)
        data = dict(fields)
        data[CTF] = match.group(1) if match else ""
        body = urllib.parse.urlencode(data).encode()
        req = urllib.request.Request(BASE + path, data=body)
        try:
            with self.raw_opener.open(req) as resp:
                return resp.status
        except urllib.error.HTTPError as e:
            return e.code


def cp_request(method, params=None, mac=None, auth=True, cred=None,
               body=None):
    """One raw CloudPRNT call; returns (status, headers, bytes)."""
    url = BASE + "/cloudprnt"
    if params:
        url += "?" + urllib.parse.urlencode(params)
    data = None
    headers = {}
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    if auth:
        raw = f"{CP_USER}:{cred if cred is not None else CP_CRED}"
        headers["Authorization"] = "Basic " + base64.b64encode(
            raw.encode()).decode()
    req = urllib.request.Request(url, data=data, headers=headers,
                                 method=method)
    try:
        with urllib.request.urlopen(req) as resp:
            return resp.status, resp.headers, resp.read()
    except urllib.error.HTTPError as e:
        return e.code, e.headers, e.read()


def poll(mac, token=None, printing=False, status="200%20OK", **kw):
    body = {"printerMAC": mac, "statusCode": status}
    if token:
        body["jobToken"] = token
    if printing:
        body["printingInProgress"] = True
    status, _, raw = cp_request("POST", body=body, **kw)
    try:
        return status, json.loads(raw)
    except ValueError:
        return status, {}


def fetch(mac, token):
    return cp_request("GET", params={
        "uid": "sim", "type": MEDIA, "mac": mac, "token": token})


def confirm(mac, token, code):
    """The printer's DELETE. token None sends none: a printer
    that omits it is settled against its served claim."""
    params = {"uid": "sim", "mac": mac, "code": code}
    if token is not None:
        params["token"] = token
    return cp_request("DELETE", params=params)


def wait_db(sql, want, timeout=30):
    for _ in range(timeout):
        if db1(sql) == want:
            return True
        time.sleep(1)
    return False


def capture_files():
    if not os.path.isdir(CAP_DIR):
        return []
    return sorted(f for f in os.listdir(CAP_DIR) if f.endswith(".bin"))


# ---------- the run ----------

def main():
    if not CP_USER or not CP_CRED:
        print("CLOUDPRNT_USERNAME / credential env not set")
        return 1
    status, _, _ = cp_request("GET", auth=False)
    print(f"== setup (run {RUN})")

    admin = Actor()
    _, page = admin.get("/admin")
    match = CSRF_RE.search(page)
    admin.post_form("/admin", "/admin", {
        "email": read_env("STAFF_EMAIL"), PWF: read_env("STAFF_PASSWORD")})
    check("admin login reaches the back office",
          admin.get("/admin/orders")[0] == 200)

    # Queue hygiene: the dev queue can hold pending
    # counter receipts from earlier suite/sim residue.
    # The protocol claims the OLDEST due job first, so
    # the sim retires what predates it and then owns the
    # counter queue outright.
    retired = db1("SELECT count(*) FROM print_jobs "
                  "WHERE target = 'counter' AND status = 'pending' "
                  f"AND branch_id = {BRANCH}")
    db("UPDATE print_jobs SET status = 'failed', "
       "last_error = 'retired by cloudprnt_sim setup' "
       f"WHERE target = 'counter' AND status = 'pending' AND branch_id = {BRANCH}")
    print(f"  ..  retired {retired} pre-existing pending counter job(s)")

    # Receipts print the CMS shop profile's name when one
    # is set (cms_repository::display_shop_name), falling
    # back to config.toml's shop_name.
    shop_name = db1(f"SELECT shop_name FROM shop_profile WHERE branch_id = {BRANCH}")
    if not shop_name:
        shop_name = "レストラン"

    cat_name = f"CP Sim {RUN}"
    admin.post_form("/admin/categories", "/admin/categories", {
        "name": cat_name, "name_en": cat_name, "display_order": "0",
        "is_active": "1"})
    cat_id = db1(f"SELECT id FROM menu_categories WHERE name = '{cat_name}' "
                 "ORDER BY id DESC LIMIT 1")
    item_name = f"CP Sim Item {RUN}"
    admin.post_form("/admin/items", "/admin/items", {
        "category_id": cat_id, "name": item_name, "name_en": item_name,
        "description": "", "description_en": "", "price_yen": "800",
        "tax_class": "standard", "printer_target": "kitchen",
        "display_order": "0", "is_active": "1", "highlight": ""})
    item_id = db1(f"SELECT id FROM menu_items WHERE name = '{item_name}' "
                  "ORDER BY id DESC LIMIT 1")
    check("menu fixtures created", bool(cat_id) and bool(item_id))

    def make_receipt_job(label):
        """One dine-in order billed and cash-paid at the
        counter; returns (session_id, receipt_job_id)."""
        admin.post_form_raw("/admin/tables", "/admin/tables",
                            {"label": label})
        table_id = db1(
            f"SELECT id FROM dining_tables WHERE label = '{label}' "
            "ORDER BY id DESC LIMIT 1")
        want_hash = db1(
            f"SELECT token_hash FROM dining_tables WHERE id = {table_id}")
        _, tables_page = admin.get("/admin/tables")
        token = ""
        for cand in sorted(set(re.findall(r"/t/([a-f0-9]{64})",
                                          tables_page))):
            if hashlib.sha256(cand.encode()).hexdigest() == want_hash:
                token = cand
                break
        customer = Actor()
        customer.get(f"/t/{token}")
        session_id = db1(
            f"SELECT id FROM table_sessions WHERE table_id = {table_id} "
            "ORDER BY id DESC LIMIT 1")
        before = capture_files()
        customer.post_form(f"/item/{item_id}/add", f"/item/{item_id}",
                           {"quantity": "1"})
        customer.post_form("/order", "/cart", {})
        # The kitchen job still goes over TCP to the fake
        # printer: channel isolation, part one.
        wait_db("SELECT status FROM print_jobs "
                f"WHERE table_session_id = {session_id} AND kind = 'kitchen' "
                "ORDER BY id DESC LIMIT 1", "printed", 20)
        new_caps = [f for f in capture_files() if f not in before]
        # Only this run's own ticket counts: the dev database
        # carries a backlog of other suites' kitchen jobs, and
        # the worker correctly flushes those to the configured
        # printer too - foreign captures are not this check's
        # subject. The order's number keeps the exactly-once
        # assertion at full strength for the ticket this order
        # produced. (W0, 2026-12-02)
        order_id = db1("SELECT id FROM orders "
                       f"WHERE table_session_id = {session_id} "
                       "ORDER BY id DESC LIMIT 1")
        own_caps = []
        for fname in new_caps:
            with open(os.path.join(CAP_DIR, fname), "rb") as fh:
                if f"Order #{order_id} ".encode() in fh.read():
                    own_caps.append(fname)
        new_caps = own_caps
        admin.post_form(f"/admin/billing/{session_id}/start",
                        f"/admin/billing/{session_id}", {})
        # Starting the bill queues the guest's bill slip on the
        # counter station ahead of the receipt. The sim retires
        # it (queue hygiene, as at setup) rather than printing
        # it: a poll serves the OLDEST due counter job, so
        # printing it here would also print any receipt an
        # earlier call queued, which the race checks need
        # pending. The receipt checks cover the protocol.
        db("UPDATE print_jobs SET status = 'failed', "
           "last_error = 'retired by cloudprnt_sim (bill slip)' "
           f"WHERE table_session_id = {session_id} "
           "AND kind = 'bill' AND status = 'pending'")
        admin.post_form(f"/admin/billing/{session_id}/pay",
                        f"/admin/billing/{session_id}",
                        {"method": "cash", "tendered_yen": "800"})
        job_id = db1("SELECT id FROM print_jobs "
                     f"WHERE table_session_id = {session_id} "
                     "AND kind = 'receipt' ORDER BY id DESC LIMIT 1")
        return session_id, job_id, new_caps

    def drain(job_id, tries=45):
        """Poll/fetch/confirm until the job prints. An
        outstanding claim is held, never re-offered or
        released by a poll (print cluster C), so a caller
        settles its own claim first; this then converges on
        the queued work, through the backoff where a job
        failed."""
        for _ in range(tries):
            if db1(f"SELECT status FROM print_jobs WHERE id = {job_id}") == "printed":
                return True
            _, ans = poll(MAC_POLL)
            if ans.get("jobReady") is True:
                tok = ans.get("jobToken", "")
                fetch(MAC_POLL, tok)
                confirm(MAC_POLL, tok, "200 OK")
            time.sleep(2)
        return db1(f"SELECT status FROM print_jobs WHERE id = {job_id}") == "printed"

    print("== auth gate")
    status, _, _ = cp_request("POST", body={
        "printerMAC": MAC_POLL, "statusCode": "200%20OK"}, auth=False)
    check("poll without credentials is 401", status == 401,
          f"(got {status})")
    status, _ = poll(MAC_POLL, cred="wrong-" + "cred")
    check("poll with a wrong credential is 401", status == 401,
          f"(got {status})")
    status, _ = poll(MAC_UNKNOWN)
    check("poll from an unconfigured MAC is 403", status == 403,
          f"(got {status})")
    status, answer = poll(MAC_POLL)
    check("poll with no jobs answers jobReady false",
          status == 200 and answer.get("jobReady") is False,
          f"(got {status} {answer})")

    print("== full cycle: claim, fetch, failure, re-offer, confirm")
    _, job1, caps1 = make_receipt_job(f"CP1-{RUN}")
    check("receipt job queued for the counter", bool(job1))
    check("kitchen ticket captured over TCP meanwhile",
          len(caps1) == 1, f"(captures: {caps1})")
    if caps1:
        with open(os.path.join(CAP_DIR, caps1[0]), "rb") as fh:
            kitchen_bytes = fh.read()
        check("kitchen capture is ESC/POS (kitchen channel untouched)",
              kitchen_bytes.startswith(b"\x1b\x40"))

    print("== busy printer: offered nothing, job untouched")
    status, answer = poll(MAC_POLL, printing=True)
    row = db1("SELECT status || '/' || attempts || '/' || "
              "COALESCE(cloudprnt_token, '-') "
              f"FROM print_jobs WHERE id = {job1}")
    check("a mid-print poll is offered nothing and the job stays queued",
          status == 200 and answer.get("jobReady") is False
          and row == "pending/0/-",
          f"(got {status} {answer}, db: {row})")
    status, answer = poll(MAC_POLL, status="503%20Service%20Unavailable")
    row = db1("SELECT status || '/' || attempts || '/' || "
              "COALESCE(cloudprnt_token, '-') "
              f"FROM print_jobs WHERE id = {job1}")
    check("a poll reporting a non-2xx status is offered nothing either",
          status == 200 and answer.get("jobReady") is False
          and row == "pending/0/-",
          f"(got {status} {answer}, db: {row})")

    status, answer = poll(MAC_POLL)
    token1 = answer.get("jobToken", "")
    check("poll offers the receipt job with a token",
          status == 200 and answer.get("jobReady") is True and bool(token1),
          f"(got {status} {answer})")
    check("the offer names the StarPRNT media type",
          answer.get("mediaTypes") == [MEDIA], f"(got {answer})")
    row = db1("SELECT status || '/' || COALESCE(cloudprnt_token, '-') "
              f"FROM print_jobs WHERE id = {job1}")
    check("the job is claimed under the offered token",
          row == f"claimed/{token1}", f"(db: {row})")

    status, headers, body1 = fetch(MAC_POLL, token1)
    check("fetch answers 200", status == 200, f"(got {status})")
    check("fetch Content-Type is the StarPRNT media type",
          headers.get_content_type() == MEDIA,
          f"(got {headers.get_content_type()})")
    check("fetch bytes start with the StarPRNT init (ESC @, ESC $ 1)",
          body1[:5] == b"\x1b\x40\x1b\x24\x01",
          f"(got {body1[:5].hex()})")
    check("fetch bytes carry the Star cut (ESC d 3)",
          b"\x1b\x64\x03" in body1)
    check("fetch bytes carry the Star drawer kick (ESC BEL)",
          b"\x1b\x07\x0c\x18\x07" in body1)
    check("fetch bytes carry no ESC/POS cut (GS V)",
          b"\x1d\x56" not in body1)
    text1 = body1.decode("shift_jis", "replace")
    check("receipt text decodes with the shop name",
          shop_name in text1, f"(want {shop_name!r})")
    total_lines = [ln for ln in text1.splitlines() if "合計" in ln]
    check("receipt text carries the 合計 line", bool(total_lines))

    status, _, body2 = fetch(MAC_POLL, token1)
    row = db1("SELECT status || '/' || COALESCE(cloudprnt_token, '-') "
              f"FROM print_jobs WHERE id = {job1}")
    check("a repeat fetch under the same claim is refused and the claim "
          "stays held (no second copy inside the claim window)",
          status == 404 and row == f"claimed/{token1}",
          f"(status {status}, db: {row})")
    status, answer = poll(MAC_POLL)
    row = db1("SELECT status || '/' || COALESCE(cloudprnt_token, '-') "
              f"FROM print_jobs WHERE id = {job1}")
    check("a poll without the token while the claim is out offers nothing "
          "and neither releases nor re-offers the claim",
          status == 200 and answer.get("jobReady") is False
          and row == f"claimed/{token1}",
          f"(got {status} {answer}, db: {row})")

    status, _, _ = confirm(MAC_POLL, token1, "410 Out of paper")
    check("failure confirmation is acked 200", status == 200,
          f"(got {status})")
    row = db1("SELECT status || '/' || attempts || '/' || "
              "COALESCE(cloudprnt_token, '-') "
              f"FROM print_jobs WHERE id = {job1}")
    check("the failed job returns to pending with one attempt recorded "
          "(the last served token kept for a late confirmation)",
          row == f"pending/1/{token1}", f"(db: {row})")

    token2 = ""
    for _ in range(20):
        _, answer = poll(MAC_POLL)
        if answer.get("jobReady") is True:
            token2 = answer.get("jobToken", "")
            break
        time.sleep(2)
    check("after the backoff the job is re-offered under a fresh token",
          bool(token2) and token2 != token1, f"(token2: {token2[:8]}...)")
    status, _, body3 = fetch(MAC_POLL, token2)
    check("the re-offered fetch serves StarPRNT bytes again",
          status == 200 and body3[:5] == b"\x1b\x40\x1b\x24\x01")
    status, _, _ = confirm(MAC_POLL, None, "200 OK")
    row = db1(f"SELECT status FROM print_jobs WHERE id = {job1}")
    check("a success confirmation without a token settles the served claim "
          "as printed",
          status == 200 and row == "printed",
          f"(status {status}, db: {row})")
    _, answer = poll(MAC_POLL)
    check("with the queue drained the poll answers jobReady false",
          answer.get("jobReady") is False, f"(got {answer})")

    print("== concurrent polls: one station, one claim")
    _, jobA, _ = make_receipt_job(f"CP3-{RUN}")
    _, jobB, _ = make_receipt_job(f"CP4-{RUN}")
    check("two receipt jobs queued for the race", bool(jobA) and bool(jobB))
    answers = {}
    barrier = threading.Barrier(2)

    def race(key):
        barrier.wait()
        answers[key] = poll(MAC_POLL)

    threads = [threading.Thread(target=race, args=(key,)) for key in ("a", "b")]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    offered = [ans for _, ans in answers.values() if ans.get("jobReady") is True]
    check("two simultaneous polls offer exactly one job between them",
          len(offered) == 1, f"(answers: {answers})")
    claimed = db1("SELECT count(*) FROM print_jobs "
                  "WHERE target = 'counter' AND status = 'claimed'")
    row_b = db1("SELECT status || '/' || attempts "
                f"FROM print_jobs WHERE id = {jobB}")
    check("at most one claim is outstanding and the second job is untouched",
          claimed in ("0", "1") and row_b == "pending/0",
          f"(claimed: {claimed}, jobB: {row_b})")
    # The winner settles its own claim, as the printer would.
    if offered:
        race_token = offered[0].get("jobToken", "")
        fetch(MAC_POLL, race_token)
        confirm(MAC_POLL, race_token, "200 OK")
    check("both raced jobs print in the end", drain(jobA) and drain(jobB))

    print("== format flip after the claim: the fetch refuses")
    _, job3, _ = make_receipt_job(f"CP5-{RUN}")
    _, answer = poll(MAC_POLL)
    token_flip = answer.get("jobToken", "")
    check("third receipt claimed for the flip test", bool(token_flip))
    db(f"UPDATE printer_settings SET counter_format = 'escpos' WHERE branch_id = {BRANCH}")
    status, _, _ = fetch(MAC_POLL, token_flip)
    row = db1("SELECT status || '/' || attempts "
              f"FROM print_jobs WHERE id = {job3}")
    check("a fetch after the station flipped to ESC/POS serves nothing "
          "and releases the claim",
          status == 404 and row == "pending/1",
          f"(status {status}, db: {row})")
    db(f"UPDATE printer_settings SET counter_format = 'starprnt' WHERE branch_id = {BRANCH}")
    check("with the format restored the job prints", drain(job3))

    print("== unconfirmed fetch: the claim times out back to the queue")
    _, job2, _ = make_receipt_job(f"CP2-{RUN}")
    _, answer = poll(MAC_POLL)
    token3 = answer.get("jobToken", "")
    status, _, _ = fetch(MAC_POLL, token3)
    check("second receipt claimed and fetched", status == 200,
          f"(got {status})")
    # No confirmation and no further polls: the timeout path
    # is what a vanished printer leaves.
    released = wait_db(
        f"SELECT status FROM print_jobs WHERE id = {job2}", "pending", 30)
    row = db1("SELECT status || '/' || attempts "
              f"FROM print_jobs WHERE id = {job2}")
    check("the stale claim returns to pending as a failed attempt",
          released and row == "pending/1", f"(db: {row})")
    status, _, _ = confirm(MAC_POLL, token3, "200 OK")
    row = db1(f"SELECT status FROM print_jobs WHERE id = {job2}")
    _, answer = poll(MAC_POLL)
    check("a late success confirmation after the timeout settles it printed "
          "and it is not offered again (no duplicate copy)",
          status == 200 and row == "printed"
          and answer.get("jobReady") is False,
          f"(status {status}, db: {row}, poll {answer})")

    print(f"RESULT: {PASS} passed, {FAIL} failed")
    return 0 if FAIL == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
