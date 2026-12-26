"""Browser regression checks for MH-37 (WORKBOOK_MENU_HOMEPAGE.md):
a tap on a View all / Show less toggle must only expand or collapse
its row and never open a dish panel. Run by test_homepage.sh against
the public homepage, which it only reads. Prints one "PASS <check>",
"FAIL <check>: <detail>" or "SKIP <check>: <reason>" line per check."""
import asyncio
import sys

from playwright.async_api import async_playwright

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:3200/"
OPEN = "document.querySelectorAll(':popover-open').length"


def report(name, ok, detail=""):
    print(("PASS " if ok else "FAIL ") + name + ("" if ok else ": " + str(detail)))


async def page_for(browser, lang, touch):
    ctx = await browser.new_context(viewport={"width": 390, "height": 844}, has_touch=touch, is_mobile=touch)
    page = await ctx.new_page()
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    await page.goto(BASE)
    await page.wait_for_load_state("load")
    if lang == "en":
        await page.click("button.lang-button:has-text('English')")
        await page.wait_for_load_state("load")
    await page.wait_for_timeout(500)
    return ctx, page, errors


async def center(locator):
    box = await locator.bounding_box()
    return box["x"] + box["width"] / 2, box["y"] + box["height"] / 2


async def toggle_row(page, row_id, tag, how):
    rail = page.locator(f"#{row_id}")
    toggle = page.locator(f'[data-autoslide-toggle][aria-controls="{row_id}"]')
    await rail.scroll_into_view_if_needed()
    await page.wait_for_timeout(1500)  # the row is sliding now
    await toggle.scroll_into_view_if_needed()
    await page.wait_for_timeout(200)
    x, y = await center(toggle)
    if how == "touch":
        await page.touchscreen.tap(x, y)
    else:
        await page.mouse.click(x, y)
    await page.wait_for_timeout(500)
    expanded = await rail.evaluate("r => r.classList.contains('is-expanded')")
    opened = await page.evaluate(OPEN)
    report(f"{tag} MH-37 {how} View all on {row_id} expands the row only", expanded and opened == 0,
           {"expanded": expanded, "panels open": opened})
    await toggle.scroll_into_view_if_needed()
    await page.wait_for_timeout(200)
    x, y = await center(toggle)
    if how == "touch":
        await page.touchscreen.tap(x, y)
    else:
        await page.mouse.click(x, y)
    await page.wait_for_timeout(500)
    collapsed = await rail.evaluate("r => !r.classList.contains('is-expanded')")
    opened = await page.evaluate(OPEN)
    report(f"{tag} MH-37 {how} Show less on {row_id} collapses the row only", collapsed and opened == 0,
           {"collapsed": collapsed, "panels open": opened})


async def count_opens(page, tag, how):
    count = page.locator("#menu-row > li:not([data-autoslide-copy]) .home-menu-count").first
    await count.scroll_into_view_if_needed()
    await page.wait_for_timeout(200)
    x, y = await center(count)
    if how == "touch":
        await page.touchscreen.tap(x, y)
    else:
        await page.mouse.click(x, y)
    await page.wait_for_timeout(500)
    opened = await page.evaluate(OPEN)
    report(f"{tag} MH-37 {how} tap on a count still opens its panel", opened == 1, opened)
    await page.keyboard.press("Escape")
    await page.wait_for_timeout(300)


async def main():
    async with async_playwright() as p:
        browser = await p.chromium.launch()
        for lang in ("ja", "en"):
            tag = f"390 {lang}"
            ctx, page, errors = await page_for(browser, lang, True)
            if await page.locator('[data-autoslide-toggle][aria-controls="menu-row"]:visible').count() == 0:
                report(f"{tag} MH-37 the Our menu row overflows and shows View all", False, "toggle hidden")
            else:
                await toggle_row(page, "menu-row", tag, "touch")
            sections = await page.eval_on_selector_all(
                ".home-feature [data-autoslide]", "rs => rs.filter(r => !r.closest('[hidden]')).map(r => r.id)")
            visible = [s for s in sections
                       if await page.locator(f'[data-autoslide-toggle][aria-controls="{s}"]:visible').count()]
            if visible:
                await toggle_row(page, visible[0], tag, "touch")
            else:
                print(f"SKIP {tag} MH-37 section row: the default branch has no food & drink section")
            await count_opens(page, tag, "touch")
            # 76ee577 kept: a tap whose page moves under the finger
            # still toggles (and opens nothing); a drag does not.
            CDP = await ctx.new_cdp_session(page)
            rail = page.locator("#menu-row")
            toggle = page.locator('[data-autoslide-toggle][aria-controls="menu-row"]')
            await toggle.scroll_into_view_if_needed()
            await page.wait_for_timeout(300)
            x, y = await center(toggle)
            await CDP.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
            await page.evaluate("window.scrollBy(0, 60)")
            await page.wait_for_timeout(50)
            await CDP.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
            await page.wait_for_timeout(500)
            moved_tap = await rail.evaluate("r => r.classList.contains('is-expanded')")
            report(f"{tag} MH-37 a tap the page moves under still toggles, opening nothing",
                   moved_tap and await page.evaluate(OPEN) == 0, moved_tap)
            if moved_tap:
                await toggle.click()
                await page.wait_for_timeout(400)
            await toggle.scroll_into_view_if_needed()
            await page.wait_for_timeout(300)
            x, y = await center(toggle)
            await CDP.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
            for step in range(1, 6):
                await CDP.send("Input.dispatchTouchEvent", {"type": "touchMove", "touchPoints": [{"x": x, "y": y - step * 12}]})
            await CDP.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
            await page.wait_for_timeout(500)
            dragged = await rail.evaluate("r => r.classList.contains('is-expanded')")
            report(f"{tag} MH-37 a drag that starts on View all does not toggle", not dragged, dragged)
            report(f"{tag} MH-37 no script errors", not errors, errors)
            await ctx.close()
            # Mouse and keyboard paths.
            ctx, page, errors = await page_for(browser, lang, False)
            if await page.locator('[data-autoslide-toggle][aria-controls="menu-row"]:visible').count():
                await toggle_row(page, "menu-row", tag, "mouse")
                await count_opens(page, tag, "mouse")
                toggle = page.locator('[data-autoslide-toggle][aria-controls="menu-row"]')
                await toggle.focus()
                await page.keyboard.press("Enter")
                await page.wait_for_timeout(300)
                a = await page.locator("#menu-row").evaluate("r => r.classList.contains('is-expanded')")
                await page.keyboard.press(" ")
                await page.wait_for_timeout(300)
                b = await page.locator("#menu-row").evaluate("r => r.classList.contains('is-expanded')")
                report(f"{tag} MH-37 Enter and Space toggle the row, opening nothing",
                       a and not b and await page.evaluate(OPEN) == 0, (a, b))
            await ctx.close()
        await browser.close()


asyncio.run(main())
