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

const envInfo = await page.evaluate(() => ({
  hasHtmx: typeof window.htmx !== 'undefined',
  scripts: Array.from(document.scripts).map(s => s.src.split('/').pop()),
  formDataset: { ...document.querySelector('form[action="/admin/logout"]').dataset },
  bodyAttrs: Array.from(document.body.attributes).map(a => a.name + '=' + a.value).join(' '),
}));
console.log('ENV', JSON.stringify(envInfo));

const traffic = [];
page.on('request', r => { if (r.url().includes('logout')) traffic.push(['request', r.method(), r.url()]); });
page.on('response', r => { if (r.url().includes('logout')) traffic.push(['response', r.status(), r.url()]); });
page.on('requestfailed', r => { if (r.url().includes('logout')) traffic.push(['failed', r.failure() && r.failure().errorText, r.url()]); });

await page.locator('button.admin-logout-button').first().click();
await page.waitForTimeout(1500);
console.log('AFTER CLICK', JSON.stringify({ traffic, url: page.url() }));

// Direct requestSubmit as a control: does the form itself navigate?
if (page.url().includes('/admin/orders')) {
  const nav = page.waitForNavigation({ timeout: 5000 }).then(() => 'navigated').catch(() => 'no-nav');
  await page.evaluate(() => document.querySelector('form[action="/admin/logout"]').requestSubmit());
  console.log('REQUESTSUBMIT', JSON.stringify({ nav: await nav, traffic, url: page.url() }));
}
await browser.close();
console.log('PROBE3 DONE');
