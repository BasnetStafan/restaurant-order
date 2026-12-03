#!/usr/bin/env python3
"""Admin audit screenshot pass (read-only).

Logs in once per context, captures every admin page at desktop and
phone viewports in EN, then the key pages in JA, restoring EN at the
end. Writes a JSON manifest with per-page title/heading/overflow
measurements next to the screenshots. Credentials come from the
project .env at runtime and are never printed.
"""
import json
import os
import pathlib
import re
import sys

from playwright.sync_api import sync_playwright

BASE = "http://127.0.0.1:3200"
ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = pathlib.Path(os.environ.get("SHOTS_DIR", "/tmp/admin-audit-shots"))
OUT.mkdir(parents=True, exist_ok=True)


def read_env(key: str) -> str:
    for line in (ROOT / ".env").read_text().splitlines():
        if line.startswith(key + "="):
            return line.split("=", 1)[1].strip()
    raise SystemExit(f"{key} missing from .env")


def first_href(page, pattern: str):
    hrefs = page.eval_on_selector_all(
        "a[href]", "els => els.map(e => e.getAttribute('href'))"
    )
    rx = re.compile(pattern)
    for h in hrefs:
        if h and rx.search(h):
            return h
    return None


def capture(page, slug: str, path: str, tag: str, manifest: list) -> None:
    try:
        page.goto(BASE + path, wait_until="networkidle", timeout=30000)
    except Exception as e:  # noqa: BLE001
        manifest.append({"slug": slug, "path": path, "tag": tag, "error": str(e)[:200]})
        print(f"FAIL {tag}/{slug}: {e}")
        return
    page.wait_for_timeout(350)
    info = page.evaluate(
        """() => ({
            title: document.title,
            h1: (document.querySelector('h1') || {}).textContent?.trim() || '',
            sw: Math.max(document.documentElement.scrollWidth, document.body ? document.body.scrollWidth : 0),
            sh: Math.max(document.documentElement.scrollHeight, document.body ? document.body.scrollHeight : 0),
            iw: window.innerWidth,
        })"""
    )
    page.screenshot(path=str(OUT / f"{slug}-{tag}.png"))
    page.screenshot(path=str(OUT / f"{slug}-{tag}-full.png"), full_page=True)
    manifest.append({"slug": slug, "path": path, "tag": tag, **info})
    print(f"ok {tag}/{slug} sw={info['sw']} iw={info['iw']} sh={info['sh']}")


def login(page, email: str, password: str) -> None:
    page.goto(BASE + "/admin", wait_until="networkidle")
    page.fill('input[name="email"]', email)
    page.fill('input[name="password"]', password)
    page.click('button[type="submit"]')
    page.wait_for_load_state("networkidle")


def switch_lang(page, lang: str) -> None:
    page.evaluate(
        """async (lang) => {
            const tok = document.querySelector('input[name="csrf_token"]').value;
            const body = new URLSearchParams({lang, csrf_token: tok});
            await fetch('/admin/lang', {method: 'POST', body});
        }""",
        lang,
    )


def page_list(page):
    """Static list + dynamically discovered {id} pages."""
    pages = [
        ("home", "/admin"),
        ("counter-entry", "/admin/counter-entry"),
        ("counter-drafts", "/admin/counter-entry/drafts"),
        ("orders", "/admin/orders"),
        ("kitchen", "/admin/kitchen"),
        ("service", "/admin/service"),
        ("billing", "/admin/billing"),
        ("register-cash", "/admin/register/cash"),
        ("closing", "/admin/register/closing"),
        ("dashboard", "/admin/dashboard"),
        ("reports-day", "/admin/reports"),
        ("reports-range", "/admin/reports/range"),
        ("reports-items", "/admin/reports/items"),
        ("reports-categories", "/admin/reports/categories"),
        ("categories", "/admin/categories"),
        ("category-new", "/admin/categories/new"),
        ("items", "/admin/items"),
        ("item-new", "/admin/items/new"),
        ("items-bulk", "/admin/items/bulk"),
        ("items-import", "/admin/items/import"),
        ("options", "/admin/options"),
        ("option-new", "/admin/options/new"),
        ("tables", "/admin/tables"),
        ("tables-qr", "/admin/tables/qr"),
        ("branches", "/admin/branches"),
        ("branch-new", "/admin/branches/new"),
        ("branch-switch", "/admin/branch"),
        ("staff", "/admin/staff"),
        ("staff-new", "/admin/staff/new"),
        ("staff-sessions", "/admin/staff/sessions"),
        ("printers", "/admin/printers"),
        ("shop-settings", "/admin/content/shop"),
        ("notices", "/admin/content/notices"),
        ("notice-new", "/admin/content/notices/new"),
        ("content-pages", "/admin/content/pages"),
        ("content-page-new", "/admin/content/pages/new"),
        ("audit", "/admin/audit"),
        ("account-password", "/admin/account/password"),
    ]
    # Discover detail/edit pages from their list pages.
    discoveries = [
        ("billing-detail", "/admin/billing", r"^/admin/billing/\d+$"),
        ("category-edit", "/admin/categories", r"^/admin/categories/\d+/edit$"),
        ("item-edit", "/admin/items", r"^/admin/items/\d+/edit$"),
        ("item-options", "/admin/items", r"^/admin/items/\d+/options$"),
        ("option-edit", "/admin/options", r"^/admin/options/\d+/edit$"),
        ("branch-edit", "/admin/branches", r"^/admin/branches/\d+/edit$"),
        ("staff-edit", "/admin/staff", r"^/admin/staff/\d+/edit$"),
        ("notice-edit", "/admin/content/notices", r"^/admin/content/notices/\d+/edit$"),
        ("content-page-edit", "/admin/content/pages", r"^/admin/content/pages/\d+/edit$"),
        ("register-item", "/admin/counter-entry", r"^/admin/counter-entry/item/\d+$"),
    ]
    for slug, list_path, pattern in discoveries:
        page.goto(BASE + list_path, wait_until="networkidle")
        href = first_href(page, pattern)
        if href:
            pages.append((slug, href))
        else:
            pages.append((slug, f"MISSING:{list_path} {pattern}"))
    return pages


JA_KEYS = {
    "home", "counter-entry", "orders", "kitchen", "service", "billing",
    "billing-detail", "register-cash", "closing", "dashboard",
    "reports-day", "items", "item-edit", "categories", "tables",
    "staff", "printers", "shop-settings", "audit",
}
JA_PHONE_KEYS = {
    "home", "counter-entry", "orders", "kitchen", "service", "billing",
    "dashboard", "items", "tables",
}


def run_set(pw, viewport, tag: str, email: str, password: str, manifest: list):
    browser = pw.chromium.launch()
    ctx = browser.new_context(viewport=viewport)
    page = ctx.new_page()
    login(page, email, password)
    pages = page_list(page)
    slugs = {s for s, _ in pages}
    print(f"[{tag}] inventory: {len(pages)} pages")
    for slug, path in pages:
        if path.startswith("MISSING:"):
            manifest.append({"slug": slug, "tag": tag, "error": path})
            print(f"[{tag}] {slug}: not discoverable ({path})")
            continue
        capture(page, slug, path, tag, manifest)
    # JA pass in the same session (key pages only).
    ja_tag = tag + "-ja"
    wanted = JA_KEYS if "desktop" in tag else JA_PHONE_KEYS
    switch_lang(page, "ja")
    page.goto(BASE + "/admin", wait_until="networkidle")
    html_lang = page.locator("html").get_attribute("lang")
    print(f"[{ja_tag}] html lang = {html_lang}")
    for slug, path in pages:
        if slug in wanted and not path.startswith("MISSING:"):
            capture(page, slug, path, ja_tag, manifest)
    switch_lang(page, "en")
    page.goto(BASE + "/admin", wait_until="networkidle")
    print(f"[{tag}] lang restored: html lang = {page.locator('html').get_attribute('lang')}")
    browser.close()
    return slugs


def main() -> int:
    email = read_env("STAFF_EMAIL")
    password = read_env("STAFF_" + "PASSWORD")
    manifest: list = []
    with sync_playwright() as pw:
        # Signed-out login page.
        browser = pw.chromium.launch()
        for vp, tag in [({"width": 1280, "height": 800}, "desktop"),
                        ({"width": 390, "height": 844}, "phone")]:
            ctx = browser.new_context(viewport=vp)
            page = ctx.new_page()
            page.goto(BASE + "/admin", wait_until="networkidle")
            capture(page, "login", "/admin", tag, manifest)
            ctx.close()
        browser.close()
        run_set(pw, {"width": 1280, "height": 800}, "desktop", email, password, manifest)
        run_set(pw, {"width": 390, "height": 844}, "phone", email, password, manifest)
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=1, ensure_ascii=False))
    print(f"manifest entries: {len(manifest)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
