import { chromium } from 'playwright';
import fs from 'node:fs';

const env = {};
for (const line of fs.readFileSync('/home/basnet/projects/restaurant-order/.env', 'utf8').split('\n')) {
  const i = line.indexOf('=');
  if (i > 0 && !line.startsWith('#')) env[line.slice(0, i).trim()] = line.slice(i + 1).trim().replace(/^"|"$/g, '');
}

const bases = [
  ['localhost', 'http://127.0.0.1:3200'],
  ['tunnel', 'https://had-stress-more-resorts.trycloudflare.com'],
];

const browser = await chromium.launch();
for (const [name, base] of bases) {
  for (const startPage of ['/admin/orders', '/admin']) {
    const ctx = await browser.newContext();
    const page = await ctx.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(String(e).slice(0, 160)));
    page.on('console', m => { if (m.type() === 'error') errors.push('console: ' + m.text().slice(0, 160)); });
    let logoutStatus = null;
    page.on('response', r => { if (r.url().includes('/admin/logout')) logoutStatus = r.status(); });
    try {
      await page.goto(base + '/admin', { waitUntil: 'domcontentloaded', timeout: 30000 });
      await page.fill('input[name="email"]', env.STAFF_EMAIL);
      await page.fill('input[name="password"]', env.STAFF_PASSWORD);
      await page.click('button[type="submit"]');
      await page.waitForLoadState('domcontentloaded');
      const signedIn = await page.locator('text=Dashboard').first().isVisible().catch(() => false);
      await page.goto(base + startPage, { waitUntil: 'domcontentloaded', timeout: 30000 });
      const btn = page.locator('button.admin-logout-button');
      const btnCount = await btn.count();
      if (btnCount === 0) {
        console.log(JSON.stringify({ base: name, startPage, signedIn, result: 'NO LOGOUT BUTTON FOUND' }));
      } else {
        await btn.first().click();
        await page.waitForLoadState('domcontentloaded').catch(() => {});
        await page.waitForTimeout(800);
        const url = page.url();
        const loginVisible = await page.locator('input[name="password"]').first().isVisible().catch(() => false);
        console.log(JSON.stringify({ base: name, startPage, signedIn, logoutStatus, url, loginVisible, result: loginVisible ? 'LOGOUT OK' : 'LOGOUT FAILED', errors }));
      }
    } catch (e) {
      console.log(JSON.stringify({ base: name, startPage, result: 'ERROR', error: String(e).slice(0, 200), logoutStatus, errors }));
    }
    await ctx.close();
  }
}
await browser.close();
console.log('LOGOUT TEST DONE');
