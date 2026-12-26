"""First-release scope: the real-browser proof (WORKBOOK_RELEASE_SCOPE §5).

  rs_browser_proof.py BASE STAFF_JAR BRANCH_CODE OUT_DIR

The caller's branch (a throwaway suite branch) has takeout switched off
and its issuer details filled in. At 390, 768 and 1440, in English and
Japanese, this opens:
- shop settings (invoice section, takeout switch and its note);
- counter entry in takeout mode (the switched-off page);
- dine-in counter entry (no Takeout button);
- the guest takeout page for the branch (not available);
- the homepage (no takeout link; branch 1 has takeout off).
It checks the texts, the tap sizes and that nothing overflows sideways,
and saves a screenshot of each.

Prints "OK <id> <text>" / "NG <id> <text>" lines and "RESULT n failed".
The staff cookie jar is the caller's curl jar: no sign-in happens here.
"""

import re
import sys

from playwright.sync_api import sync_playwright

BASE, STAFF_JAR, CODE, OUT = sys.argv[1:5]
FAILS = 0

TEXT = {
    "en": {
        "invoice": "Invoice details",
        "issuer": "Issuer name (registered name)",
        "switch": "Take takeout orders at this branch",
        "note": "Specified Commercial Transactions Act",
        "staff_off": "Takeout is switched off for this branch",
        "guest_off": "Takeout is not available",
    },
    "ja": {
        "invoice": "インボイス（適格請求書）の記載事項",
        "issuer": "発行事業者の氏名または名称",
        "switch": "この店舗でテイクアウトの注文を受け付ける",
        "note": "特定商取引法",
        "staff_off": "この店舗ではテイクアウトを停止しています",
        "guest_off": "テイクアウトは現在ご利用いただけません",
    },
}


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


def csrf_of(page):
    m = re.search(r'name="csrf_token" value="([^"]*)"', page.content())
    return m.group(1) if m else ""


def no_sideways(page):
    return page.evaluate("document.documentElement.scrollWidth <= window.innerWidth + 1")


def min_height(page, selector):
    return page.evaluate(
        "(s) => Math.min(...Array.from(document.querySelectorAll(s)).map(e => e.getBoundingClientRect().height), 999)",
        selector)


with sync_playwright() as play:
    browser = play.chromium.launch()
    staff_ctx = browser.new_context()
    staff_ctx.add_cookies(jar_cookies(STAFF_JAR))
    staff = staff_ctx.new_page()
    guest_ctx = browser.new_context()
    guest = guest_ctx.new_page()
    guest.goto(f"{BASE}/takeout/b/{CODE}")
    for lang in ("en", "ja"):
        staff.goto(f"{BASE}/admin")
        staff_ctx.request.post(f"{BASE}/admin/lang", form={"csrf_token": csrf_of(staff), "lang": lang, "next": "/admin"},
                               max_redirects=0)
        guest.goto(f"{BASE}/takeout")
        guest.locator(".lang-toggle form").nth(0 if lang == "ja" else 1).locator("button").click()
        guest.wait_for_load_state()
        t = TEXT[lang]
        for width in (390, 768, 1440):
            size = {"width": width, "height": 900}
            tag = f"{lang}-{width}"
            staff.set_viewport_size(size)
            guest.set_viewport_size(size)

            staff.goto(f"{BASE}/admin/content/shop")
            html = staff.content()
            ok = (t["invoice"] in html and t["issuer"] in html and t["switch"] in html and t["note"] in html
                  and not staff.locator('input[name="takeout_enabled"]').is_checked() and no_sideways(staff))
            report(ok, f"RS-SET-{tag}", "shop settings: invoice section, issuer name, takeout switch (off) and its note; no sideways scroll")
            staff.locator("#shop-invoice").scroll_into_view_if_needed()
            staff.screenshot(path=f"{OUT}/settings-{tag}.png", full_page=True)

            staff.goto(f"{BASE}/admin/counter-entry?mode=takeout")
            ok = t["staff_off"] in staff.content() and min_height(staff, ".switched-off-exits a") >= 44 and no_sideways(staff)
            report(ok, f"RS-STAFF-{tag}", "counter entry in takeout mode shows the switched-off page; exits ≥44px")
            staff.screenshot(path=f"{OUT}/staff-off-{tag}.png", full_page=True)

            staff.goto(f"{BASE}/admin/counter-entry?mode=dine_in")
            ok = staff.locator('a[href="/admin/counter-entry?mode=takeout"]').count() == 0 and no_sideways(staff)
            report(ok, f"RS-CE-{tag}", "dine-in counter entry shows no Takeout button")

            guest.goto(f"{BASE}/takeout")
            ok = (t["guest_off"] in guest.content() and f'lang="{lang}"' in guest.content()
                  and min_height(guest, ".visit-ended-exits a") >= 44 and no_sideways(guest))
            report(ok, f"RS-GUEST-{tag}", "guest takeout shows the not-available page in the guest's language; top button ≥44px")
            guest.screenshot(path=f"{OUT}/guest-off-{tag}.png", full_page=True)

            guest.goto(f"{BASE}/")
            ok = guest.locator('a[href="/takeout"]').count() == 0 and no_sideways(guest)
            report(ok, f"RS-HOME-{tag}", "the homepage shows no takeout link")
            guest.screenshot(path=f"{OUT}/home-{tag}.png", full_page=False)
    browser.close()

print(f"RESULT {FAILS} failed")
