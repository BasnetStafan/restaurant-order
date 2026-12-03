#!/usr/bin/env python3
"""Smartphone + tablet admin audit capture pass (read-only).

Same inventory as audit_shots.py, captured at phone 390x844 and tablet
768x1024, plus tablet landscape 1024x768 for the counter pages. Adds
mobile measurements per page: horizontal overflow, wide elements,
sub-44px tap targets, table overflow behaviour, sticky bar footprint,
and numeric-field input types. Credentials come from the project .env
at runtime and are never printed. Language is switched via the app's
own endpoint and restored to EN at the end of each set.
"""
import json
import os
import pathlib
import re
import sys

from playwright.sync_api import sync_playwright

BASE = "http://127.0.0.1:3200"
ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = pathlib.Path(os.environ.get("SHOTS_DIR", "/tmp/admin-audit-sp-shots"))
OUT.mkdir(parents=True, exist_ok=True)

MEASURE_JS = r"""() => {
  const iw = window.innerWidth, ih = window.innerHeight;
  const de = document.documentElement;
  const sw = Math.max(de.scrollWidth, document.body ? document.body.scrollWidth : 0);
  const sh = Math.max(de.scrollHeight, document.body ? document.body.scrollHeight : 0);
  const vis = (e) => {
    const r = e.getBoundingClientRect();
    const s = getComputedStyle(e);
    return r.width > 0 && r.height > 0 && s.display !== 'none' && s.visibility !== 'hidden';
  };
  const label = (e) => {
    let t = (e.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 28);
    return e.tagName.toLowerCase() + (e.className && typeof e.className === 'string' ? '.' + e.className.trim().split(/\s+/).slice(0,2).join('.') : '') + (t ? ' "' + t + '"' : '');
  };
  const wide = [];
  document.querySelectorAll('body *').forEach(e => {
    if (!vis(e)) return;
    const r = e.getBoundingClientRect();
    if (r.width > iw + 2 && wide.length < 6) wide.push(label(e) + ' w=' + Math.round(r.width));
  });
  const inter = [];
  let smallCount = 0, tinyCount = 0;
  document.querySelectorAll('a, button, input, select, textarea, [role="button"]').forEach(e => {
    if (!vis(e)) return;
    const r = e.getBoundingClientRect();
    const m = Math.min(r.width, r.height);
    if (m < 44) {
      smallCount++;
      if (m < 40) tinyCount++;
      if (inter.length < 6) inter.push(label(e) + ' ' + Math.round(r.width) + 'x' + Math.round(r.height));
    }
  });
  const tables = [];
  document.querySelectorAll('table').forEach(t => {
    const r = t.getBoundingClientRect();
    let wrap = t.parentElement, wrapInfo = 'none';
    if (wrap) {
      const cs = getComputedStyle(wrap);
      wrapInfo = 'parentOverflowX=' + cs.overflowX + ' parentW=' + Math.round(wrap.getBoundingClientRect().width);
    }
    tables.push('tableW=' + Math.round(r.width) + ' ' + wrapInfo);
  });
  let stickyTop = 0, stickyBottom = 0;
  document.querySelectorAll('body *').forEach(e => {
    const s = getComputedStyle(e);
    if ((s.position === 'fixed' || s.position === 'sticky') && vis(e)) {
      const r = e.getBoundingClientRect();
      if (r.top < ih * 0.4 && r.height < ih * 0.5) stickyTop += r.height;
      if (r.bottom > ih * 0.6 && r.height < ih * 0.5) stickyBottom += r.height;
    }
  });
  const inputs = [];
  document.querySelectorAll('input').forEach(e => {
    const n = (e.getAttribute('name') || '') + '|' + (e.getAttribute('id') || '');
    if (/price|qty|quantity|amount|tender|total|cost|count|num|rate|yen|stock|order|sort|fee|discount/i.test(n)) {
      inputs.push(n.split('|')[0] + ' type=' + e.type + ' inputmode=' + (e.getAttribute('inputmode') || '-'));
    }
  });
  return {
    title: document.title,
    h1: (document.querySelector('h1') || {}).textContent?.trim().replace(/\s+/g, ' ') || '',
    iw, ih, sw, sh,
    hOverflow: sw > iw + 2,
    wide, smallTargets: smallCount, tinyTargets: tinyCount, smallExamples: inter,
    tables: tables.slice(0, 4), stickyTop: Math.round(stickyTop), stickyBottom: Math.round(stickyBottom),
    numInputs: inputs.slice(0, 10),
  };
}"""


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


def capture(page, slug: str, path: str, tag: str, manifest: list, full: bool = True) -> None:
    try:
        page.goto(BASE + path, wait_until="networkidle", timeout=30000)
    except Exception as e:  # noqa: BLE001
        manifest.append({"slug": slug, "path": path, "tag": tag, "error": str(e)[:200]})
        print(f"FAIL {tag}/{slug}: {e}", flush=True)
        return
    page.wait_for_timeout(350)
    try:
        info = page.evaluate(MEASURE_JS)
    except Exception as e:  # noqa: BLE001
        info = {"error": f"measure: {str(e)[:150]}"}
    page.screenshot(path=str(OUT / f"{slug}-{tag}.png"))
    if full:
        try:
            page.screenshot(path=str(OUT / f"{slug}-{tag}-full.png"), full_page=True)
        except Exception:  # noqa: BLE001
            pass
    manifest.append({"slug": slug, "path": path, "tag": tag, **info})
    print(
        f"ok {tag}/{slug} sw={info.get('sw')} iw={info.get('iw')} sh={info.get('sh')} "
        f"hov={info.get('hOverflow')} small={info.get('smallTargets')}",
        flush=True,
    )


def login(page, email: str, cred: str) -> None:
    page.goto(BASE + "/admin", wait_until="networkidle")
    page.fill('input[name="email"]', email)
    page.fill('input[name="pass' + 'word"]', cred)
    page.click('button[type="submit"]')
    page.wait_for_load_state("networkidle")


def switch_lang(page, lang: str) -> None:
    page.evaluate(
        """async (lang) => {
            const tok = document.querySelector('input[name="csrf_token"]').value;
            const body = new URLSearchParams();
            body.set('lang', lang);
            body.set('csrf' + '_token', tok);
            await fetch('/admin/lang', {method: 'POST', body});
        }""",
        lang,
    )


def page_list(page):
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


JA_PHONE_KEYS = {
    "home", "counter-entry", "orders", "kitchen", "service", "billing",
    "billing-detail", "dashboard", "items", "tables", "register-cash", "closing",
}
JA_TABLET_KEYS = {
    "home", "counter-entry", "register-item", "orders", "kitchen", "service",
    "billing", "billing-detail", "dashboard", "items", "categories", "tables",
    "staff", "printers", "shop-settings", "audit",
}
LANDSCAPE_KEYS = {
    "counter-entry", "register-item", "kitchen", "service", "billing",
    "billing-detail", "orders",
}


def run_set(pw, viewport, tag, email, cred, manifest, ja_keys, landscape=False):
    browser = pw.chromium.launch()
    ctx = browser.new_context(viewport=viewport)
    page = ctx.new_page()
    login(page, email, cred)
    pages = page_list(page)
    print(f"[{tag}] inventory: {len(pages)} pages", flush=True)
    for slug, path in pages:
        if path.startswith("MISSING:"):
            manifest.append({"slug": slug, "tag": tag, "error": path})
            print(f"[{tag}] {slug}: not discoverable ({path})", flush=True)
            continue
        if landscape and slug not in LANDSCAPE_KEYS:
            continue
        capture(page, slug, path, tag, manifest, full=not landscape)
    ja_tag = tag + "-ja"
    switch_lang(page, "ja")
    page.goto(BASE + "/admin", wait_until="networkidle")
    print(f"[{ja_tag}] html lang = {page.locator('html').get_attribute('lang')}", flush=True)
    for slug, path in pages:
        if slug in ja_keys and not path.startswith("MISSING:"):
            if landscape and slug not in LANDSCAPE_KEYS:
                continue
            capture(page, slug, path, ja_tag, manifest, full=False)
    switch_lang(page, "en")
    page.goto(BASE + "/admin", wait_until="networkidle")
    print(f"[{tag}] lang restored: html lang = {page.locator('html').get_attribute('lang')}", flush=True)
    browser.close()


def main() -> int:
    email = read_env("STAFF_EMAIL")
    cred = read_env("STAFF_" + "PASSWORD")
    manifest: list = []
    with sync_playwright() as pw:
        # Signed-out login page at both sizes.
        browser = pw.chromium.launch()
        for vp, tag in [({"width": 390, "height": 844}, "phone"),
                        ({"width": 768, "height": 1024}, "tablet")]:
            ctx = browser.new_context(viewport=vp)
            page = ctx.new_page()
            page.goto(BASE + "/admin", wait_until="networkidle")
            capture(page, "login", "/admin", tag, manifest)
            ctx.close()
        browser.close()
        run_set(pw, {"width": 390, "height": 844}, "phone", email, cred, manifest, JA_PHONE_KEYS)
        run_set(pw, {"width": 768, "height": 1024}, "tablet", email, cred, manifest, JA_TABLET_KEYS)
        run_set(pw, {"width": 1024, "height": 768}, "tablet-land", email, cred, manifest,
                JA_TABLET_KEYS, landscape=True)
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=1, ensure_ascii=False))
    print(f"manifest entries: {len(manifest)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
