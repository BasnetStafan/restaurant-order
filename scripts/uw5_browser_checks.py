"""UX Wave 5 behaviour checks that need a real browser (run by
scripts/test_ux_wave5.sh; workbook WORKBOOK_UX_WAVE5.md).

  filters  BASE GUEST_JAR HIDE_A HIDE_B SHOW_C
      UW5-38/39: pressing "No wheat" hides the wheat item AND the
      item whose allergens were never checked, keeps the checked
      allergen-free item; Clear filters shows every card again.
  split    BASE STAFF_JAR SESSION_ID
      UW5-10, UW5-14: split a ¥10,000 bill 3 ways, pay a round ¥4,000
      part, reload: the paid part shows and the rest re-spreads
      as 2 x ¥3,000.

Each check prints "OK <id> <text>" or "NG <id> <text>" lines. The
cookie jars are the suite's curl jars (Netscape format), so no
extra sign-in happens here.
"""

import sys

from playwright.sync_api import sync_playwright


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
            cookies.append({
                "name": name,
                "value": value,
                "domain": domain,
                "path": path_,
                "secure": secure == "TRUE",
                "httpOnly": http_only,
            })
    return cookies


def report(ok, check_id, text):
    print(("OK " if ok else "NG ") + check_id + " " + text)


def visible(page, item_id):
    return page.locator(f'[data-menu-card]:has(a[href="/item/{item_id}"])').first.is_visible()


def filters(page, base, hide_a, hide_b, show_c):
    page.goto(base + "/menu")
    chip = page.locator('[data-filter-chip="no-wheat"]')
    if chip.count() == 0:
        report(False, "UW5-38", "no 'No wheat' chip on the menu")
        return
    before = all(visible(page, i) for i in (hide_a, hide_b, show_c))
    chip.click()
    pressed = chip.get_attribute("aria-pressed") == "true"
    after = (not visible(page, hide_a), not visible(page, hide_b), visible(page, show_c))
    report(before and pressed and all(after), "UW5-39",
           f"No wheat hides the wheat item and the unchecked item, keeps the checked one {after}")
    page.fill("[data-menu-search]", "zz-no-such-dish")
    empty = page.locator("[data-filter-empty]").is_visible()
    page.locator("[data-filter-clear]").click()
    cleared = all(visible(page, i) for i in (hide_a, hide_b, show_c))
    report(empty and cleared, "UW5-38",
           "chips and search combine; the no-match note offers Clear filters, which shows every card")


def split(page, base, session_id):
    page.goto(f"{base}/admin/billing/{session_id}")
    page.evaluate(f"localStorage.removeItem('timuru.split.{session_id}')")
    page.reload()
    page.locator(".pay-split-open").click()
    page.locator(".pay-split-step").nth(1).click()
    parts = page.locator("button.pay-split-part").evaluate_all(
        "els => els.map(e => Number(e.dataset.splitAmount))")
    field = page.locator("[data-pay-panel] [name='amount_yen']").input_value().replace(",", "")
    report(parts == [3333, 3333, 3334] and field == "3333", "UW5-10",
           f"3 parts of ¥10,000 are {parts}, the first fills the amount ({field})")
    token = page.locator("input[name='csrf_token']").first.get_attribute("value")
    response = page.request.post(
        f"{base}/admin/billing/{session_id}/pay",
        form={"method": "cash", "tendered_yen": "4000", "amount_yen": "4000", "csrf_token": token},
        headers={"x-csrf-token": token},
    )
    page.reload()
    paid = page.locator(".pay-split-part.is-paid").all_inner_texts()
    rest = page.locator("button.pay-split-part").evaluate_all(
        "els => els.map(e => Number(e.dataset.splitAmount))")
    report(response.status < 400 and len(paid) == 1 and "4,000" in paid[0] and rest == [3000, 3000],
           "UW5-14", f"after a round ¥4,000 part the rest re-spreads: paid {paid}, next {rest}")


def main():
    mode, base, jar = sys.argv[1], sys.argv[2], sys.argv[3]
    with sync_playwright() as play:
        browser = play.chromium.launch()
        context = browser.new_context(viewport={"width": 390, "height": 844})
        context.add_cookies(jar_cookies(jar))
        page = context.new_page()
        if mode == "filters":
            filters(page, base, *sys.argv[4:7])
        elif mode == "split":
            split(page, base, sys.argv[4])
        browser.close()


if __name__ == "__main__":
    main()
