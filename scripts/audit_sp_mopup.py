#!/usr/bin/env python3
"""Mopup: register-item page at SP sizes + phone drawer-open state."""
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from audit_sp_shots import BASE, OUT, MEASURE_JS, login, page_list, read_env, switch_lang  # noqa: E402
from playwright.sync_api import sync_playwright  # noqa: E402


def cap(page, slug, path, tag, manifest):
    page.goto(BASE + path, wait_until="networkidle", timeout=30000)
    page.wait_for_timeout(350)
    info = page.evaluate(MEASURE_JS)
    page.screenshot(path=str(OUT / f"{slug}-{tag}.png"))
    manifest.append({"slug": slug, "path": path, "tag": tag, **info})
    print(f"ok {tag}/{slug} sw={info['sw']} iw={info['iw']} sh={info['sh']} small={info['smallTargets']}", flush=True)


def main() -> int:
    email = read_env("STAFF_EMAIL")
    cred = read_env("STAFF_" + "PASSWORD")
    manifest = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        # Discover the register-item URL at desktop width.
        ctx = browser.new_context(viewport={"width": 1280, "height": 800})
        page = ctx.new_page()
        login(page, email, cred)
        pages = dict(page_list(page))
        item_path = pages.get("register-item", "")
        print("register-item path:", item_path, flush=True)
        ctx.close()
        if item_path and not item_path.startswith("MISSING"):
            for vp, tag in [({"width": 390, "height": 844}, "phone"),
                            ({"width": 768, "height": 1024}, "tablet"),
                            ({"width": 1024, "height": 768}, "tablet-land")]:
                ctx = browser.new_context(viewport=vp)
                page = ctx.new_page()
                login(page, email, cred)
                cap(page, "register-item", item_path, tag, manifest)
                if tag in ("phone", "tablet"):
                    switch_lang(page, "ja")
                    cap(page, "register-item", item_path, tag + "-ja", manifest)
                    switch_lang(page, "en")
                ctx.close()
        # Phone drawer-open state on home.
        ctx = browser.new_context(viewport={"width": 390, "height": 844})
        page = ctx.new_page()
        login(page, email, cred)
        page.goto(BASE + "/admin", wait_until="networkidle")
        page.wait_for_timeout(300)
        try:
            page.click("button.admin-burger", timeout=3000)
            page.wait_for_timeout(450)
            page.screenshot(path=str(OUT / "home-phone-drawer.png"))
            info = page.evaluate(MEASURE_JS)
            manifest.append({"slug": "home-drawer", "path": "/admin", "tag": "phone", **info})
            print("ok phone/home-drawer", flush=True)
        except Exception as e:  # noqa: BLE001
            print("drawer FAIL:", str(e)[:150], flush=True)
        ctx.close()
        browser.close()
    mp = OUT / "manifest-mopup.json"
    mp.write_text(json.dumps(manifest, indent=1, ensure_ascii=False))
    print("mopup entries:", len(manifest))
    return 0


if __name__ == "__main__":
    sys.exit(main())
