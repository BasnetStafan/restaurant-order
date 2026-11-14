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

const info = await page.evaluate(() => {
  const form = document.querySelector('form[action="/admin/logout"]');
  if (!form) return { found: false };
  return {
    found: true,
    className: form.className,
    outerStart: form.outerHTML.slice(0, 220),
    matchesLogoutClass: form.matches('.admin-logout-form'),
    hasToken: !!form.querySelector('input[name="csrf_token"]'),
    btnType: form.querySelector('button') ? form.querySelector('button').type : null,
  };
});
console.log('FORM INFO', JSON.stringify(info));

// Attempt 1: dismiss dialogs (Playwright default) -> observe
let dialogs = [];
page.on('dialog', async d => { dialogs.push(d.message()); await d.dismiss(); });
let logoutStatus = null;
page.on('response', r => { if (r.url().includes('/admin/logout')) logoutStatus = r.status(); });
await page.locator('button.admin-logout-button').first().click();
await page.waitForTimeout(700);
console.log('DISMISS RUN', JSON.stringify({ dialogs, logoutStatus, url: page.url() }));

// Attempt 2: accept dialogs -> observe
dialogs = []; logoutStatus = null;
page.removeAllListeners('dialog');
page.on('dialog', async d => { dialogs.push(d.message()); await d.accept(); });
await page.locator('button.admin-logout-button').first().click().catch(e => console.log('click2 err', String(e).slice(0, 120)));
await page.waitForTimeout(900);
const loginVisible = await page.locator('input[name="password"]').first().isVisible().catch(() => false);
console.log('ACCEPT RUN', JSON.stringify({ dialogs, logoutStatus, url: page.url(), loginVisible }));
await browser.close();
console.log('PROBE DONE');
