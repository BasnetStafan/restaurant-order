#!/usr/bin/env python3
import json, pathlib, sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from audit_sp_shots import BASE, OUT, MEASURE_JS, login, read_env, switch_lang
from playwright.sync_api import sync_playwright

PATH = "/admin/counter-entry/item/132?mode=dine_in"
email = read_env("STAFF_EMAIL")
cred = read_env("STAFF_" + "PASSWORD")
manifest = []
with sync_playwright() as pw:
    browser = pw.chromium.launch()
    for vp, tag in [({"width": 390, "height": 844}, "phone"),
                    ({"width": 768, "height": 1024}, "tablet"),
                    ({"width": 1024, "height": 768}, "tablet-land")]:
        ctx = browser.new_context(viewport=vp)
        page = ctx.new_page()
        login(page, email, cred)
        for suffix, lang in [("", None), ("-ja", "ja")]:
            if lang: switch_lang(page, "ja")
            page.goto(BASE + PATH, wait_until="networkidle", timeout=30000)
            page.wait_for_timeout(350)
            info = page.evaluate(MEASURE_JS)
            page.screenshot(path=str(OUT / f"register-item-{tag}{suffix}.png"))
            manifest.append({"slug": "register-item", "path": PATH, "tag": tag + suffix, **info})
            print(f"ok {tag}{suffix} sw={info['sw']} sh={info['sh']} small={info['smallTargets']}", flush=True)
            if lang: switch_lang(page, "en")
        ctx.close()
    browser.close()
(OUT / "manifest-mopup2.json").write_text(json.dumps(manifest, indent=1, ensure_ascii=False))
print("done", len(manifest))
