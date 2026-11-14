import { chromium } from 'playwright';
import fs from 'node:fs';

const env = {};
for (const line of fs.readFileSync('/home/basnet/projects/restaurant-order/.env', 'utf8').split('\n')) {
  const i = line.indexOf('=');
  if (i > 0 && !line.startsWith('#')) env[line.slice(0, i).trim()] = line.slice(i + 1).trim().replace(/^"|"$/g, '');
}

const browser = await chromium.launch();
const ctx = await browser.newContext();
await ctx.addInitScript(() => {
  window.__pd = [];
  const orig = Event.prototype.preventDefault;
  Event.prototype.preventDefault = function () {
    if (this.type === 'submit' || this.type === 'click') {
      window.__pd.push({ type: this.type, target: (this.target && (this.target.action || this.target.className || this.target.tagName)) || '', stack: new Error().stack.split('\n').slice(1, 5).join(' | ') });
    }
    return orig.call(this);
  };
});
const page = await ctx.newPage();
await page.goto('http://127.0.0.1:3200/admin', { waitUntil: 'domcontentloaded' });
await page.fill('input[name="email"]', env.STAFF_EMAIL);
await page.fill('input[name="password"]', env.STAFF_PASSWORD);
await page.click('button[type="submit"]');
await page.waitForLoadState('domcontentloaded');
await page.goto('http://127.0.0.1:3200/admin/orders', { waitUntil: 'domcontentloaded' });
await page.evaluate(() => { window.__pd = []; });
await page.locator('button.admin-logout-button').first().click();
await page.waitForTimeout(1200);
const pd = await page.evaluate(() => window.__pd);
console.log('PREVENTDEFAULT CALLS', JSON.stringify(pd, null, 1));
console.log('URL', page.url());
await browser.close();
console.log('PROBE4 DONE');
