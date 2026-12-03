#!/usr/bin/env python3
"""Phone-width screenshot pass for the W3 i18n suite
(check I18N-11 in docs/workbooks/WORKBOOK_I18N.md).

Logs the bootstrap staff account in through the real form
at a 390x844 phone viewport, captures the admin home in
English and Japanese and the items page in Japanese, and
fails if any captured page overflows horizontally
(document scrollWidth > 390). Screenshots land in
$SHOTS_DIR (default /tmp/w3-i18n).

Credentials come from the project .env at runtime and are
never printed — the same discipline as scripts/lib.sh.
"""
import os
import pathlib
import sys

from playwright.sync_api import sync_playwright

BASE = "http://127.0.0.1:3200"
ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = pathlib.Path(os.environ.get("SHOTS_DIR", "/tmp/w3-i18n"))
WIDTH = 390


def read_env(key: str) -> str:
    for line in (ROOT / ".env").read_text().splitlines():
        if line.startswith(key + "="):
            return line.split("=", 1)[1].strip()
    raise SystemExit(f"{key} missing from .env")


def overflow(page) -> int:
    return page.evaluate(
        "() => Math.max(document.documentElement.scrollWidth, document.body.scrollWidth)"
    )


def shot(page, name: str) -> bool:
    page.screenshot(path=str(OUT / name))
    width = overflow(page)
    print(f"{name}: scrollWidth={width}")
    return width <= WIDTH


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    email = read_env("STAFF_EMAIL")
    password = read_env("STAFF_PASSWORD")
    ok = True
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        page = browser.new_page(viewport={"width": WIDTH, "height": 844})
        page.goto(BASE + "/admin")
        page.fill('input[name="email"]', email)
        page.fill('input[name="password"]', password)
        page.click('button[type="submit"]')
        page.wait_for_load_state("networkidle")

        # The account's stored preference decides the
        # landing locale; normalize to English first so
        # the pass is independent of it.
        def switch(lang: str) -> None:
            page.evaluate(
                """async (lang) => {
                    const tok = document.querySelector('input[name="csrf_token"]').value;
                    const body = new URLSearchParams({lang, csrf_token: tok});
                    await fetch('/admin/lang', {method: 'POST', body});
                }""",
                lang,
            )
            page.goto(BASE + "/admin")
            page.wait_for_load_state("networkidle")

        if page.locator("html").get_attribute("lang") != "en":
            switch("en")
        if "Order entry (tables)" not in page.content():
            print("login did not reach the EN home menu")
            return 1
        ok &= shot(page, "home-en.png")

        # Switch to Japanese through the real endpoint,
        # with the CSRF token the middleware injected.
        switch("ja")
        page.wait_for_load_state("networkidle")
        if "注文入力（テーブル）" not in page.content():
            print("JA home menu did not render after the switch")
            return 1
        ok &= shot(page, "home-ja.png")

        page.goto(BASE + "/admin/items")
        page.wait_for_load_state("networkidle")
        ok &= shot(page, "items-ja.png")
        browser.close()
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
