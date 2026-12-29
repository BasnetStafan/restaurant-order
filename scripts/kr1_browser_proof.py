"""KR-1 table access: the real-browser proof (WORKBOOK_TABLE_ACCESS §7).

  kr1_browser_proof.py BASE STAFF_JAR TABLE_TOKEN ITEM_ID OUT_DIR

Drives phones as separate browser contexts: three phones join one
visit and order, the bill is paid, a billed-out phone reopens the
link while the table is free (a new visit) and again while the next
party orders (C-04c), a late phone joins and one phone is removed. Then it opens
S-11 (tiles), S-12 (Phones panel), S-05 (board), C-08 (orders) and
C-04c at 390, 768 and 1440 in English and Japanese, checks the
texts, the tool sizes and that nothing overflows sideways, and saves
a screenshot of each.

Prints "OK <id> <text>" / "NG <id> <text>" lines. The staff cookie
jar is the caller's curl jar (Netscape format): no sign-in happens
here.
"""

import re
import subprocess
import sys

from playwright.sync_api import sync_playwright

BASE, STAFF_JAR, TOKEN, ITEM, OUT = sys.argv[1:6]
FAILS = 0


def report(ok, check_id, text):
    global FAILS
    if not ok:
        FAILS += 1
    print(f"{'OK' if ok else 'NG'} {check_id} {text}", flush=True)


def jar_cookies(path):
    cookies = []
    with open(path, encoding="utf-8") as handle:
        for raw in handle:
            line = raw.rstrip("\n")
            http_only = line.startswith("#HttpOnly_")
            if http_only:
                line = line[len("#HttpOnly_"):]
            if not line or line.startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) != 7:
                continue
            domain, _, path_, secure, _, name, value = parts
            cookies.append({"name": name, "value": value, "domain": domain,
                            "path": path_, "secure": secure == "TRUE", "httpOnly": http_only})
    return cookies


def db1(sql):
    out = subprocess.run(
        ["docker", "exec", "agentic-db", "psql", "-U", "agentic", "-d", "restaurant_order",
         "-tAc", sql], capture_output=True, text=True, check=True)
    return out.stdout.strip().splitlines()[0] if out.stdout.strip() else ""


def csrf_of(page):
    html = page.content()
    m = re.search(r'name="csrf_token" value="([^"]*)"', html)
    return m.group(1) if m else ""


def post(page, path, form, referer="/menu"):
    """A form post from the page's own context (its cookies), with the
    CSRF token of a real page; returns the final URL path."""
    page.goto(BASE + referer)
    data = dict(form)
    data["csrf_token"] = csrf_of(page)
    total = page.query_selector("input[name=confirmed_total]")
    if total and path == "/order":
        data["confirmed_total"] = total.get_attribute("value")
    resp = page.context.request.post(BASE + path, form=data, max_redirects=0)
    return resp.status, resp.headers.get("location", "")


def no_sideways(page):
    return page.evaluate("document.documentElement.scrollWidth <= window.innerWidth + 1")


with sync_playwright() as play:
    browser = play.chromium.launch()

    def phone():
        context = browser.new_context(viewport={"width": 390, "height": 844})
        return context, context.new_page()

    staff_ctx = browser.new_context(viewport={"width": 768, "height": 1024})
    staff_ctx.add_cookies(jar_cookies(STAFF_JAR))
    staff = staff_ctx.new_page()

    # Three phones join one visit; the third 20 minutes in.
    (c1, p1), (c2, p2), (c3, p3) = phone(), phone(), phone()
    p1.goto(f"{BASE}/t/{TOKEN}")
    p2.goto(f"{BASE}/t/{TOKEN}")
    table_id = db1(f"SELECT t.id FROM dining_tables t WHERE t.token_hash = encode(sha256('{TOKEN}'::bytea), 'hex')")
    sid = db1(f"SELECT id FROM table_sessions WHERE table_id = {table_id} AND status <> 'closed' ORDER BY id DESC LIMIT 1")
    db1(f"UPDATE table_sessions SET opened_at = now() - interval '20 minutes' WHERE id = {sid} RETURNING id")
    p3.goto(f"{BASE}/t/{TOKEN}")
    report(p1.url.endswith("/menu") and p3.url.endswith("/menu"), "KB-01",
           "three phones open the table link in a browser and land on the menu")
    post(p1, f"/item/{ITEM}/add", {"quantity": "1"})
    post(p3, f"/item/{ITEM}/add", {"quantity": "1"})
    status, _ = post(p3, "/order", {}, referer="/cart")
    first_order = db1(f"SELECT id FROM orders WHERE table_session_id = {sid} ORDER BY id DESC LIMIT 1")
    post(p2, f"/item/{ITEM}/add", {"quantity": "2"})
    post(p2, "/order", {}, referer="/cart")
    phones = db1(f"SELECT string_agg(p.phone_no::text, ',' ORDER BY o.id) FROM orders o JOIN table_session_phones p ON p.id = o.phone_id WHERE o.table_session_id = {sid}")
    report(phones == "3,2", "KB-02", f"Phone 3 and Phone 2 each placed a round (rounds by phone: {phones})")
    # C-08 of the first visit, while it is open (Japanese, the guest default).
    p3.goto(f"{BASE}/orders")
    report("スマホ 3" in p3.content(), "KB-03", "C-08 shows スマホ 3 on the third phone's round")
    p3.screenshot(path=f"{OUT}/c08-visit1-ja-390.png", full_page=True)

    # Pay the bill at the counter.
    staff.goto(f"{BASE}/admin/billing/{sid}")
    token = csrf_of(staff)
    staff_ctx.request.post(f"{BASE}/admin/billing/{sid}/start", form={"csrf_token": token}, max_redirects=0)
    staff.goto(f"{BASE}/admin/billing/{sid}")
    token = csrf_of(staff)
    staff_ctx.request.post(f"{BASE}/admin/billing/{sid}/pay",
                           form={"csrf_token": token, "method": "cash", "tendered_yen": "100000"},
                           max_redirects=0)
    report(db1(f"SELECT status FROM table_sessions WHERE id = {sid}") == "closed", "KB-04", "the bill is paid and the visit closed")

    # The billed-out phone reopens the link: free table, then during the next party.
    p1.goto(f"{BASE}/t/{TOKEN}")
    again = db1(f"SELECT id FROM table_sessions WHERE table_id = {table_id} AND status <> 'closed'")
    report(p1.url.endswith("/menu") and again not in ("", sid), "KB-05", "a billed-out phone reopening the link at the free table opens a new visit")
    # Nobody uses it for 20 minutes, so it makes way for the next party.
    db1(f"UPDATE table_sessions SET opened_at = opened_at - interval '20 minutes' WHERE id = {again} RETURNING id")
    db1(f"UPDATE table_session_phones SET joined_at = joined_at - interval '20 minutes' WHERE table_session_id = {again} RETURNING id")
    (c4, p4), (c5, p5), (c6, p6) = phone(), phone(), phone()
    p4.goto(f"{BASE}/t/{TOKEN}")
    sid2 = db1(f"SELECT id FROM table_sessions WHERE table_id = {table_id} AND status <> 'closed' ORDER BY id DESC LIMIT 1")
    post(p4, f"/item/{ITEM}/add", {"quantity": "1"})
    post(p4, "/order", {}, referer="/cart")
    p1.goto(f"{BASE}/t/{TOKEN}")
    joined = db1(f"SELECT count(*) FROM table_session_phones WHERE table_session_id = {sid2}")
    report(p1.url.endswith("/visit-ended") and joined == "1", "KB-06",
           "the same phone during the next party's visit sees C-04c and does not join")
    # The next party: a late phone, and one phone removed by staff.
    db1(f"UPDATE table_sessions SET opened_at = now() - interval '20 minutes' WHERE id = {sid2} RETURNING id")
    p5.goto(f"{BASE}/t/{TOKEN}")
    p6.goto(f"{BASE}/t/{TOKEN}")
    staff.goto(f"{BASE}/admin/billing/{sid2}")
    token = csrf_of(staff)
    staff_ctx.request.post(f"{BASE}/admin/table-sessions/{sid2}/phones/3/remove",
                           form={"csrf_token": token}, max_redirects=0)
    status, location = post(p6, f"/item/{ITEM}/add", {"quantity": "1"})
    report(status == 303 and location.endswith("/visit-ended"), "KB-07", "the removed Phone 3 is refused with C-04c")

    shots = 0
    for lang in ("en", "ja"):
        staff.goto(f"{BASE}/admin")
        staff_ctx.request.post(f"{BASE}/admin/lang", form={"csrf_token": csrf_of(staff), "lang": lang, "next": "/admin"},
                               max_redirects=0)
        # Each guest switches language with the page's own toggle (C-05).
        p4.goto(f"{BASE}/orders")
        p4.locator(".lang-toggle form").nth(0 if lang == "ja" else 1).locator("button").click()
        p4.wait_for_load_state()
        p1.goto(f"{BASE}/visit-ended")
        p1.locator(".lang-toggle form").nth(0 if lang == "ja" else 1).locator("button").click()
        p1.wait_for_load_state()
        report(p1.url.endswith("/visit-ended") and f'lang="{lang}"' in p1.content(), f"KB-LANG-{lang}",
               "the C-04c language toggle switches the page and returns to it")
        for width in (390, 768, 1440):
            height = 844 if width == 390 else (1024 if width == 768 else 900)
            tag = f"{lang}-{width}"
            for page in (staff, p1, p4):
                page.set_viewport_size({"width": width, "height": height})

            staff.goto(f"{BASE}/admin/billing?view=tiles")
            tile = staff.locator(".billing-tile", has_text=db1(f"SELECT label FROM dining_tables WHERE id = {table_id}")).first
            tile_text = tile.inner_text()
            want = ("2 phones", "New phone · ", "Blocked attempt · ") if lang == "en" else ("スマホ2台", "新しいスマホ · ", "ブロックされた操作 · ")
            report(all(w in tile_text for w in want) and no_sideways(staff), f"KB-S11-{tag}",
                   f"S-11 tile shows {' / '.join(w.strip(' ·') for w in want)}; no sideways scroll")
            staff.screenshot(path=f"{OUT}/s11-{tag}.png", full_page=True)

            staff.goto(f"{BASE}/admin/billing/{sid2}")
            panel = staff.locator("#bill-phones")
            panel_text = panel.inner_text() if panel.count() else ""
            removed_word = "Removed" if lang == "en" else "外しました"
            heading = "Phones at this table" if lang == "en" else "このテーブルのスマホ"
            label1 = "Phone 1" if lang == "en" else "スマホ 1"
            buttons = staff.locator(".bill-phone-remove")
            tall = all(buttons.nth(i).bounding_box()["height"] >= 44 for i in range(buttons.count()))
            body = staff.locator("#bill-body").inner_text()
            report(heading in panel_text and removed_word in panel_text and buttons.count() == 2 and tall
                   and f"· {label1} ·" in body and no_sideways(staff), f"KB-S12-{tag}",
                   "S-12 Phones panel: 3 phones, Phone 3 removed, two remove tools ≥44px; the round reads Phone 1")
            panel.scroll_into_view_if_needed()
            staff.screenshot(path=f"{OUT}/s12-{tag}.png", full_page=True)

            staff.goto(f"{BASE}/admin/orders")
            board = staff.locator("#board").inner_text()
            blocked = "Blocked attempts today" if lang == "en" else "本日ブロックされた操作"
            report(blocked in board and label1 in board and no_sideways(staff), f"KB-S05-{tag}",
                   "S-05 board lists today's blocked attempts and the round's phone label")
            staff.screenshot(path=f"{OUT}/s05-{tag}.png", full_page=True)

            p4.goto(f"{BASE}/orders")
            guest_label = "Phone 1" if lang == "en" else "スマホ 1"
            report(guest_label in p4.locator("main").inner_text() and no_sideways(p4), f"KB-C08-{tag}",
                   f"C-08 shows '{guest_label}' on the next party's round")
            p4.screenshot(path=f"{OUT}/c08-{tag}.png", full_page=True)

            p1.goto(f"{BASE}/t/{TOKEN}")
            title = "Your visit to this table has ended. Thank you!" if lang == "en" else "このテーブルでのご利用は終了しました。ありがとうございました。"
            exits = p1.locator(".visit-ended-exits a")
            # The takeout exit shows only while the first branch takes takeout (RS-03).
            want_exits = 2 if db1("SELECT takeout_enabled FROM shop_profile WHERE branch_id = 1") == "t" else 1
            exit_ok = exits.count() == want_exits and all(exits.nth(i).bounding_box()["height"] >= 44 for i in range(want_exits))
            report(p1.url.endswith("/visit-ended") and title in p1.content() and exit_ok and no_sideways(p1),
                   f"KB-C04c-{tag}", "C-04c reached from the table link: title, guidance, exits ≥44px")
            p1.screenshot(path=f"{OUT}/c04c-{tag}.png", full_page=True)
            shots += 5
    report(shots == 30, "KB-SHOTS", f"{shots} screenshots saved to {OUT}")
    browser.close()

print(f"RESULT {FAILS} failed")
sys.exit(1 if FAILS else 0)
