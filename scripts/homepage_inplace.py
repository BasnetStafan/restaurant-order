"""Browser checks for the homepage's in-place dish lists (workbook
WORKBOOK_MENU_HOMEPAGE.md, MH-32..MH-36). Run by test_homepage.sh
against the public homepage, which it only reads. Prints one
"PASS <check>" or "FAIL <check>: <detail>" line per check."""
import asyncio
import sys

from playwright.async_api import async_playwright

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:3200/"

STATE = """() => ({
  open: [...document.querySelectorAll('.home-cat-list')]
          .filter(l => getComputedStyle(l).display !== 'none').map(l => l.id),
  expanded: [...document.querySelectorAll('li:not([data-autoslide-copy]) [data-cat-toggle][aria-expanded="true"]')]
          .map(c => c.dataset.catToggle),
  panels: document.querySelectorAll('[popover], dialog, [role="dialog"], :popover-open').length
})"""


def report(name, ok, detail=""):
    print(("PASS " if ok else "FAIL ") + name + ("" if ok else ": " + str(detail)))


async def check(browser, width, height, lang):
    mobile = width < 700
    ctx = await browser.new_context(viewport={"width": width, "height": height},
                                    has_touch=mobile, is_mobile=mobile)
    page = await ctx.new_page()
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    await page.goto(BASE)
    await page.wait_for_load_state("load")
    if lang == "en":
        await page.click("button.lang-button:has-text('English')")
        await page.wait_for_load_state("load")
    await page.wait_for_timeout(500)
    await page.evaluate("document.querySelectorAll('.rv').forEach(e => e.classList.add('in'))")
    tag = f"{width} {lang}"
    ids = await page.eval_on_selector_all(
        "#menu-row > li:not([data-autoslide-copy]) [data-cat-toggle]",
        "a => a.map(x => x.dataset.catToggle)")
    if len(ids) < 2:
        report(f"{tag} at least two categories", False, len(ids))
        await ctx.close()
        return

    async def tap(i):
        sel = f'#menu-row > li:not([data-autoslide-copy]) [data-cat-toggle="{ids[i]}"]'
        if mobile:
            await page.locator("#menu-row").evaluate(
                "(r, id) => { const c = r.querySelector('[data-cat-toggle=\"' + id + '\"]').closest('li');"
                " r.scrollLeft = c.offsetLeft - 22; }", ids[i])
        control = page.locator(sel)
        await control.scroll_into_view_if_needed()
        await page.wait_for_timeout(200)
        box = await control.bounding_box()
        x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
        if mobile:
            await page.touchscreen.tap(x, y)
        else:
            await page.mouse.click(x, y)
        await page.wait_for_timeout(400)
        return round((await control.bounding_box())["y"] - box["y"])

    shift = await tap(0)
    s = await page.evaluate(STATE)
    report(f"{tag} MH-32 expands in place", s["open"] == [f"dishes-{ids[0]}"] and s["expanded"] == [ids[0]], s)
    gap = await page.evaluate(
        "(id) => Math.round(document.getElementById('dishes-' + id).getBoundingClientRect().top -"
        " document.querySelector('#menu-row > li:not([data-autoslide-copy]) [data-cat-toggle=\"' + id + '\"]')"
        ".closest('li').getBoundingClientRect().bottom)", ids[0])
    report(f"{tag} MH-32 list sits directly beneath the entry", 0 <= gap <= 60, gap)
    rows = await page.locator(f"#dishes-{ids[0]} .home-dish").count()
    report(f"{tag} MH-32 dish rows shown", rows > 0, rows)
    shift2 = await tap(1)
    s = await page.evaluate(STATE)
    report(f"{tag} MH-33 accordion keeps one open", s["open"] == [f"dishes-{ids[1]}"] and s["expanded"] == [ids[1]], s)
    shift3 = await tap(1)
    s = await page.evaluate(STATE)
    report(f"{tag} MH-33 second tap collapses", s["open"] == [] and s["expanded"] == [], s)
    report(f"{tag} MH-33 the tapped control stays still", max(abs(shift), abs(shift2), abs(shift3)) <= 2,
           (shift, shift2, shift3))
    report(f"{tag} MH-34 no panel or dialog opens", s["panels"] == 0, s["panels"])
    control = page.locator(f'#menu-row > li:not([data-autoslide-copy]) [data-cat-toggle="{ids[0]}"]')
    await control.focus()
    await page.keyboard.press("Enter")
    await page.wait_for_timeout(250)
    a = (await page.evaluate(STATE))["open"]
    await page.keyboard.press(" ")
    await page.wait_for_timeout(250)
    b = (await page.evaluate(STATE))["open"]
    report(f"{tag} MH-35 Enter and Space toggle", a == [f"dishes-{ids[0]}"] and b == [], (a, b))
    overflow = await page.evaluate("document.documentElement.scrollWidth > innerWidth + 1")
    report(f"{tag} MH-36 no horizontal overflow, no script errors", not overflow and not errors, (overflow, errors))
    await ctx.close()


async def main():
    async with async_playwright() as p:
        browser = await p.chromium.launch()
        for width, height in ((390, 844), (1440, 900)):
            for lang in ("ja", "en"):
                await check(browser, width, height, lang)
        ctx = await browser.new_context(viewport={"width": 390, "height": 844}, java_script_enabled=False)
        page = await ctx.new_page()
        await page.goto(BASE)
        first = page.locator("[data-cat-toggle]").first
        href = await first.get_attribute("href")
        await first.click()
        await page.wait_for_timeout(300)
        visible = await page.locator(href).is_visible() if href and href.startswith("#dishes-") else False
        report("no-JS MH-35 the count links to its list, which shows", visible, href)
        await browser.close()


asyncio.run(main())
