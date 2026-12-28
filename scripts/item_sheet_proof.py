"""The item sheet's add answers, in a real browser (WORKBOOK_UX_WAVE4
W4-49, W4-50).

  item_sheet_proof.py BASE TABLE_TOKEN TABLE_ID ITEM_ID OUT_DIR

Six phones (390, 768 and 1440 px, English and Japanese) scan one
table and open the item in the menu's sheet. First the add is
answered with an error and with an empty page: the sheet must say so
and stay usable. Then the visit is closed in the database, as a
payment does, and each phone taps Add to cart (again, while the sheet
is still there): it must land on the "visit has ended" page with one blocked attempt recorded.

Prints "OK <id> <text>" / "NG <id> <text>" lines, then DONE.
"""

import os
import subprocess
import sys

from playwright.sync_api import sync_playwright

BASE, TOKEN, TABLE_ID, ITEM, OUT = sys.argv[1:6]
TITLE = {
    "en": "Your visit to this table has ended",
    "ja": "このテーブルでのご利用は終了しました",
}
CASES = [(lang, width) for lang in ("en", "ja") for width in (390, 768, 1440)]


def db1(sql):
    done = subprocess.run(
        ["docker", "exec", "agentic-db", "psql", "-U", "agentic", "-d", "restaurant_order", "-tAc", sql],
        capture_output=True, text=True, check=True)
    return done.stdout.strip().split("\n")[0]


def report(good, check_id, text):
    print(f"{'OK' if good else 'NG'} {check_id} {text}", flush=True)


def blocked():
    return int(db1("SELECT count(*) FROM table_access_events "
                   f"WHERE table_id = {TABLE_ID} AND kind = 'add_refused'"))


def answer(status):
    """A route handler answering with no cart fragment."""
    return lambda route: route.fulfill(status=status, content_type="text/html", body="<p>x</p>")


def overflow(page):
    return page.evaluate(
        "document.documentElement.scrollWidth - document.documentElement.clientWidth")


os.makedirs(OUT, exist_ok=True)
with sync_playwright() as p:
    browser = p.chromium.launch()
    phones = []
    for lang, width in CASES:
        context = browser.new_context(viewport={"width": width, "height": 844})
        page = context.new_page()
        page.goto(f"{BASE}/t/{TOKEN}")
        page.goto(f"{BASE}/menu")
        toggle = page.locator(f".lang-toggle form:has(input[value={lang}]) button")
        if "lang-active" not in (toggle.get_attribute("class") or ""):
            toggle.click()
            page.wait_for_load_state()
        page.locator(f".product-card h3 a[href='/item/{ITEM}']").first.click()
        page.wait_for_selector("[data-modal-body] .add-to-cart-button")
        phones.append((lang, width, context, page))

    for lang, width, _, page in phones:
        button = page.locator("[data-modal-body] .add-to-cart-button")
        fine = True
        for status in (500, 200):
            page.route("**/item/*/add", answer(status))
            button.click()
            try:
                page.wait_for_selector("[data-add-refusal]:not(:empty)", timeout=3000)
            except Exception:
                fine = False
            fine = fine and button.is_enabled() and page.locator("[data-item-modal]").is_visible()
            if status == 500:
                page.screenshot(path=f"{OUT}/w4-50-{lang}-{width}.png")
                page.evaluate("document.querySelectorAll('[data-add-refusal]').forEach(n => n.remove())")
            page.unroute("**/item/*/add")
        report(fine and overflow(page) <= 0, "W4-50",
               f"{lang} {width}: a failed add shows a message and the sheet stays usable")

    db1(f"UPDATE table_sessions SET status = 'closed', closed_at = now() "
        f"WHERE table_id = {TABLE_ID} AND status <> 'closed'")
    for lang, width, context, page in phones:
        before = blocked()
        button = page.locator("[data-modal-body] .add-to-cart-button")
        for _ in range(2):
            if "/visit-ended" not in page.url and button.count():
                button.click()
                try:
                    page.wait_for_url("**/visit-ended", timeout=2000)
                except Exception:
                    pass
        shown = TITLE[lang] in page.inner_text("body")
        page.screenshot(path=f"{OUT}/w4-49-{lang}-{width}.png")
        added = blocked() - before
        report(shown and added == 1 and overflow(page) <= 0, "W4-49",
               f"{lang} {width}: the tap leads to the visit-ended page (shown {shown}, blocked attempts {added})")
        context.close()
    browser.close()
print("DONE")
