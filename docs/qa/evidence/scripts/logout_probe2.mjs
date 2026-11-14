import { chromium } from 'playwright';
import fs from 'node:fs';

const env = {};
for (const line of fs.readFileSync('/home/basnet/projects/restaurant-order/.env', 'utf8').split('\n')) {
  const i = line.indexOf('=');
  if (i > 0 && !line.startsWith('#')) env[line.slice(0, i).trim()] = line.slice(i + 1).trim().replace(/^"|"$/g, '');
}

const browser = await chromium.launch();
const ctx = await browser.newContext();
const page = await ctx.newPage();
await page.goto('http://127.0.0.1:3200/admin', { waitUntil: 'domcontentloaded' });
await page.fill('input[name="email"]', env.STAFF_EMAIL);
await page.fill('input[name="password"]', env.STAFF_PASSWORD);
await page.click('button[type="submit"]');
await page.waitForLoadState('domcontentloaded');
await page.goto('http://127.0.0.1:3200/admin/orders', { waitUntil: 'domcontentloaded' });

const before = await page.evaluate(() => {
  const btn = document.querySelector('button.admin-logout-button');
  const r = btn.getBoundingClientRect();
  const cx = r.left + r.width / 2, cy = r.top + r.height / 2;
  const top = document.elementFromPoint(cx, cy);
  window.__trace = [];
  document.addEventListener('click', e => window.__trace.push(['click', e.target.className || e.target.tagName, 'defaultPrevented=' + e.defaultPrevented]), true);
  document.addEventListener('submit', e => window.__trace.push(['submit', e.target.action || '', '']), true);
  return {
    rect: { x: r.x, y: r.y, w: r.width, h: r.height },
    topElement: top ? (top.className || top.tagName) : null,
    topIsButton: top === btn,
    sidebarClass: document.querySelector('.admin-side') ? document.querySelector('.admin-side').className : null,
    bodyClass: document.body.className,
  };
});
console.log('BEFORE', JSON.stringify(before));

await page.locator('button.admin-logout-button').first().click();
await page.waitForTimeout(600);
const after = await page.evaluate(() => {
  const btn = document.querySelector('button.admin-logout-button');
  const r = btn ? btn.getBoundingClientRect() : null;
  return {
    trace: window.__trace,
    btnRect: r ? { x: r.x, y: r.y, w: r.width, h: r.height } : null,
    btnVisible: btn ? (r.width > 0 && r.height > 0) : false,
    sidebarClass: document.querySelector('.admin-side') ? document.querySelector('.admin-side').className : null,
    bodyClass: document.body.className,
    url: location.href,
  };
});
console.log('AFTER', JSON.stringify(after));
await browser.close();
console.log('PROBE2 DONE');
