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
const errors = [];
page.on('pageerror', e => errors.push(String(e).slice(0, 150)));
await page.goto('http://127.0.0.1:3200/admin', { waitUntil: 'domcontentloaded' });
await page.fill('input[name="email"]', env.STAFF_EMAIL);
await page.fill('input[name="password"]', env.STAFF_PASSWORD);
await page.click('button[type="submit"]');
await page.waitForLoadState('domcontentloaded');
await page.goto('http://127.0.0.1:3200/admin/orders', { waitUntil: 'domcontentloaded' });
const form = page.locator('form[action^="/admin/orders/"][action$="/advance"]').first();
const action = await form.getAttribute('action');
let status = null;
page.on('response', r => { if (r.url().includes('/advance')) status = r.status(); });
await form.locator('button[type="submit"]').first().click();
await page.waitForLoadState('domcontentloaded').catch(() => {});
await page.waitForTimeout(600);
console.log(JSON.stringify({ action, advancePostStatus: status, url: page.url(), errors }));
await browser.close();
console.log('ADMIN FORM TEST DONE');
