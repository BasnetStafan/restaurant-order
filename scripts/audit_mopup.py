#!/usr/bin/env python3
"""Mop-up captures for the admin audit: pages the main pass missed
(JA desktop set after the kitchen auto-refresh cascade, and the
register item page whose links carry a ?mode= query). Each capture
uses a fresh tab so no previous page's timers can interfere.
Read-only; restores EN at the end.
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


def login(page, email, password) -> None:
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


def capture(ctx, slug: str, path: str, tag: str, manifest: list) -> None:
    page = ctx.new_page()
    try:
        page.goto(BASE + path, wait_until="load", timeout=30000)
        page.wait_for_timeout(700)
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
        print(f"ok {tag}/{slug} sw={info['sw']}")
    except Exception as e:  # noqa: BLE001
        manifest.append({"slug": slug, "path": path, "tag": tag, "error": str(e)[:200]})
        print(f"FAIL {tag}/{slug}: {str(e)[:120]}")
    finally:
        page.close()


JA_DESKTOP = [
    ("service", "/admin/service"),
    ("billing", "/admin/billing"),
    ("register-cash", "/admin/register/cash"),
    ("closing", "/admin/register/closing"),
    ("dashboard", "/admin/dashboard"),
    ("reports-day", "/admin/reports"),
    ("categories", "/admin/categories"),
    ("items", "/admin/items"),
    ("tables", "/admin/tables"),
    ("staff", "/admin/staff"),
    ("printers", "/admin/printers"),
    ("shop-settings", "/admin/content/shop"),
    ("audit", "/admin/audit"),
]
JA_PHONE = [
    ("home", "/admin"),
    ("counter-entry", "/admin/counter-entry"),
    ("orders", "/admin/orders"),
    ("kitchen", "/admin/kitchen"),
    ("service", "/admin/service"),
    ("billing", "/admin/billing"),
    ("dashboard", "/admin/dashboard"),
    ("items", "/admin/items"),
    ("tables", "/admin/tables"),
]


def discover_billing_detail(ctx):
    page = ctx.new_page()
    page.goto(BASE + "/admin/billing", wait_until="networkidle")
    hrefs = page.eval_on_selector_all("a[href]", "els => els.map(e => e.getAttribute('href'))")
    page.close()
    for h in hrefs:
        if h and re.match(r"^/admin/billing/\d+$", h):
            return h
    return None


def discover_register_item(ctx):
    page = ctx.new_page()
    page.goto(BASE + "/admin/counter-entry", wait_until="networkidle")
    hrefs = page.eval_on_selector_all("a[href]", "els => els.map(e => e.getAttribute('href'))")
    page.close()
    for h in hrefs:
        if h and re.match(r"^/admin/counter-entry/item/\d+", h):
            return h
    return None


def main() -> int:
    email = read_env("STAFF_EMAIL")
    password = read_env("STAFF_" + "PASSWORD")
    manifest: list = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        # Desktop: register item (EN), then JA set.
        ctx = browser.new_context(viewport={"width": 1280, "height": 800})
        page = ctx.new_page()
        login(page, email, password)
        item_href = discover_register_item(ctx)
        detail_href = discover_billing_detail(ctx)
        if item_href:
            capture(ctx, "register-item", item_href, "desktop", manifest)
        switch_lang(page, "ja")
        for slug, path in JA_DESKTOP:
            capture(ctx, slug, path, "desktop-ja", manifest)
        if detail_href:
            capture(ctx, "billing-detail", detail_href, "desktop-ja", manifest)
        if item_href:
            capture(ctx, "register-item", item_href, "desktop-ja", manifest)
        switch_lang(page, "en")
        ctx.close()
        # Phone: register item (EN) + JA set.
        ctx = browser.new_context(viewport={"width": 390, "height": 844})
        page = ctx.new_page()
        login(page, email, password)
        if item_href:
            capture(ctx, "register-item", item_href, "phone", manifest)
        switch_lang(page, "ja")
        for slug, path in JA_PHONE:
            capture(ctx, slug, path, "phone-ja", manifest)
        switch_lang(page, "en")
        ctx.close()
        browser.close()
    (OUT / "manifest-mopup.json").write_text(json.dumps(manifest, indent=1, ensure_ascii=False))
    print(f"mopup entries: {len(manifest)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
