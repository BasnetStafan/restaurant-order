import { chromium } from 'playwright';
import fs from 'node:fs';
import path from 'node:path';

const BASE = 'http://127.0.0.1:3200';
const TOKEN_PATH = '/t/0b46e64789bbd2e989edf54123fbafe26799da7c11b9040d7f638fcaf78493e9';
const PROJECT = process.env.HOME + '/projects/restaurant-order';
const EVIDENCE = PROJECT + '/docs/qa/evidence';
fs.mkdirSync(EVIDENCE, { recursive: true });

// Read staff credentials from .env at runtime; never printed.
const envText = fs.readFileSync(PROJECT + '/.env', 'utf8');
function envVal(key) {
  for (const line of envText.split('\n')) {
    const t = line.trim();
    if (t.startsWith(key + '=')) return t.slice(key.length + 1).trim().replace(/^["']|["']$/g, '');
  }
  return null;
}
const STAFF_EMAIL = envVal('STAFF_EMAIL') || 'admin@example.com';
const STAFF_PASS = envVal('STAFF_PASSWORD');
if (!STAFF_PASS) { console.error('STAFF_PASSWORD missing in .env'); process.exit(2); }
console.log('staff email from .env:', STAFF_EMAIL);

const VIEWPORTS = [
  { w: 320, h: 568 }, { w: 375, h: 812 }, { w: 430, h: 932 },
  { w: 768, h: 1024 }, { w: 1366, h: 768 }, { w: 1920, h: 1080 },
];

const results = [];
const consoleIssues = [];

async function checkPage(page, label, viewport) {
  return await page.evaluate(({ label, viewport }) => {
    const iw = window.innerWidth;
    const de = document.documentElement;
    const sw = de.scrollWidth;
    const offenders = [];
    const all = document.querySelectorAll('*');
    for (const el of all) {
      const r = el.getBoundingClientRect();
      if (r.width > iw + 1 || r.right > iw + 1) {
        offenders.push({
          tag: el.tagName.toLowerCase(),
          cls: (el.className && typeof el.className === 'string') ? el.className.slice(0, 80) : '',
          id: el.id || '',
          width: Math.round(r.width), right: Math.round(r.right),
          text: (el.textContent || '').trim().slice(0, 40),
        });
        if (offenders.length >= 12) break;
      }
    }
    return {
      label, viewport,
      url: location.href,
      title: document.title,
      htmlLang: de.lang || '',
      innerWidth: iw, innerHeight: window.innerHeight,
      scrollWidth: sw, scrollHeight: de.scrollHeight,
      bodyScrollWidth: document.body ? document.body.scrollWidth : null,
      horizontalOverflow: sw > iw,
      hasHorizontalScrollbar: sw > iw,
      offenders,
    };
  }, { label, viewport: viewport.w + 'x' + viewport.h });
}

async function snap(page, slug, vp, label) {
  const file = path.join(EVIDENCE, `${slug}-${vp.w}x${vp.h}.png`);
  let status = null;
  try {
    const resp = await page.goto(BASE + label.url, { waitUntil: 'domcontentloaded', timeout: 20000 }).catch(e => null);
    if (resp) status = resp.status();
    await page.waitForTimeout(600);
  } catch (e) {
    results.push({ label: slug, viewport: `${vp.w}x${vp.h}`, url: label.url, error: String(e).slice(0, 300) });
    return null;
  }
  await page.screenshot({ path: file, fullPage: true }).catch(async () => {
    await page.screenshot({ path: file, fullPage: false });
  });
  const chk = await checkPage(page, slug, vp).catch(e => ({ error: String(e).slice(0, 200) }));
  chk.httpStatus = status;
  chk.file = path.basename(file);
  results.push(chk);
  console.log('captured', chk.file, 'status', status, 'overflow', chk.horizontalOverflow);
  return chk;
}

async function ensureAdmin(page) {
  await page.goto(BASE + '/admin', { waitUntil: 'domcontentloaded', timeout: 20000 });
  await page.waitForTimeout(500);
  const hasLogin = await page.locator('input[name="password"]').count();
  if (hasLogin > 0) {
    await page.fill('input[name="email"]', STAFF_EMAIL);
    await page.fill('input[name="password"]', STAFF_PASS);
    await Promise.all([
      page.waitForLoadState('domcontentloaded').catch(() => {}),
      page.click('button[type="submit"], input[type="submit"]'),
    ]);
    await page.waitForTimeout(800);
    const stillLogin = await page.locator('input[name="password"]').count();
    if (stillLogin > 0) throw new Error('LOGIN FAILED: still on login form after submit');
    console.log('admin login OK, now at', page.url());
  } else {
    console.log('admin session already authenticated at', page.url());
  }
}

const browser = await chromium.launch();
try {
  // ---- discover published /info pages from the dine-in menu footer ----
  let infoLinks = [];
  {
    const ctx = await browser.newContext({ viewport: { width: 375, height: 812 } });
    const p = await ctx.newPage();
    await p.goto(BASE + TOKEN_PATH, { waitUntil: 'domcontentloaded' }).catch(() => {});
    await p.goto(BASE + '/menu', { waitUntil: 'domcontentloaded' }).catch(() => {});
    infoLinks = await p.evaluate(() => Array.from(document.querySelectorAll('a[href^="/info/"]')).map(a => ({ href: a.getAttribute('href'), label: a.textContent.trim() })));
    console.log('info links found:', JSON.stringify(infoLinks));
    await ctx.close();
  }

  // ---- one admin login, save storage state for reuse ----
  const stateFile = PROJECT + '/tools/qa/admin-state.json';
  {
    const ctx = await browser.newContext({ viewport: { width: 1920, height: 1080 } });
    const p = await ctx.newPage();
    p.on('pageerror', e => consoleIssues.push({ page: 'admin-login-flow', error: String(e).slice(0, 200) }));
    await ensureAdmin(p);
    await ctx.storageState({ path: stateFile });
    await ctx.close();
  }

  const customerPages = [
    { slug: 'menu', url: '/menu' },
    { slug: 'item-1', url: '/item/1' },
    { slug: 'cart', url: '/cart' },
    { slug: 'bill', url: '/bill' },
  ];
  const takeoutPages = [
    { slug: 'takeout', url: '/takeout' },
    { slug: 'takeout-status', url: '/takeout/status' },
  ];
  const adminPages = [
    { slug: 'admin-dashboard', url: '/admin' },
    { slug: 'admin-orders', url: '/admin/orders' },
    { slug: 'admin-billing', url: '/admin/billing' },
    { slug: 'admin-items', url: '/admin/items' },
    { slug: 'admin-options', url: '/admin/options' },
    { slug: 'admin-staff', url: '/admin/staff' },
  ];

  for (const vp of VIEWPORTS) {
    // customer dine-in context
    {
      const ctx = await browser.newContext({ viewport: { width: vp.w, height: vp.h } });
      const p = await ctx.newPage();
      p.on('pageerror', e => consoleIssues.push({ viewport: `${vp.w}x${vp.h}`, error: String(e).slice(0, 200) }));
      await p.goto(BASE + TOKEN_PATH, { waitUntil: 'domcontentloaded', timeout: 20000 }).catch(e => console.log('token entry error', String(e).slice(0, 150)));
      await p.waitForTimeout(400);
      for (const pg of customerPages) await snap(p, pg.slug, vp, pg);
      await ctx.close();
    }
    // takeout + admin-login (unauthenticated) context
    {
      const ctx = await browser.newContext({ viewport: { width: vp.w, height: vp.h } });
      const p = await ctx.newPage();
      for (const pg of takeoutPages) await snap(p, pg.slug, vp, pg);
      await snap(p, 'admin-login', vp, { url: '/admin' });
      await ctx.close();
    }
    // admin authenticated context
    {
      const ctx = await browser.newContext({ viewport: { width: vp.w, height: vp.h }, storageState: stateFile });
      const p = await ctx.newPage();
      // verify session; if bounced to login, log in fresh in this context
      await p.goto(BASE + '/admin', { waitUntil: 'domcontentloaded' }).catch(() => {});
      if (await p.locator('input[name="password"]').count() > 0) {
        console.log('storageState not accepted at', vp.w, '- fresh login');
        await ensureAdmin(p);
      }
      for (const pg of adminPages) await snap(p, pg.slug, vp, pg);
      await ctx.close();
    }
  }

  // ---- EN menu at 375x812 (own context, toggle via the real form button) ----
  {
    const vp = { w: 375, h: 812 };
    const ctx = await browser.newContext({ viewport: { width: vp.w, height: vp.h } });
    const p = await ctx.newPage();
    await p.goto(BASE + TOKEN_PATH, { waitUntil: 'domcontentloaded' }).catch(() => {});
    await p.goto(BASE + '/menu', { waitUntil: 'domcontentloaded' }).catch(() => {});
    await p.waitForTimeout(400);
    const enBtn = p.locator('form[action="/lang"] button', { hasText: 'English' }).first();
    if (await enBtn.count() > 0) {
      await Promise.all([p.waitForLoadState('domcontentloaded').catch(() => {}), enBtn.click()]);
      await p.waitForTimeout(600);
    } else {
      console.log('EN toggle button not found');
    }
    const file = path.join(EVIDENCE, 'menu-en-375x812.png');
    await p.screenshot({ path: file, fullPage: true });
    const chk = await checkPage(p, 'menu-en', vp);
    chk.httpStatus = 200; chk.file = path.basename(file); chk.note = 'after clicking English toggle';
    results.push(chk);
    console.log('captured menu-en, htmlLang =', chk.htmlLang);
    await ctx.close();
  }

  // ---- info pages ----
  const infoNote = { infoLinks, captured: [] };
  if (infoLinks.length > 0) {
    for (const vp of [{ w: 375, h: 812 }, { w: 1366, h: 768 }]) {
      const ctx = await browser.newContext({ viewport: { width: vp.w, height: vp.h } });
      const p = await ctx.newPage();
      await p.goto(BASE + TOKEN_PATH, { waitUntil: 'domcontentloaded' }).catch(() => {});
      const slug = infoLinks[0].href.replace('/info/', '');
      await snap(p, 'info-' + slug, vp, { url: infoLinks[0].href });
      infoNote.captured.push(infoLinks[0].href + ' @ ' + vp.w + 'x' + vp.h);
      await ctx.close();
    }
  }
  fs.writeFileSync(path.join(EVIDENCE, 'info-pages.json'), JSON.stringify(infoNote, null, 2));
} finally {
  await browser.close();
}

fs.writeFileSync(path.join(EVIDENCE, 'visual-checks.json'), JSON.stringify({ generatedAt: new Date().toISOString(), base: BASE, results, consoleIssues }, null, 2));
const overflow = results.filter(r => r.horizontalOverflow);
console.log('DONE total captures:', results.length, 'with horizontal overflow:', overflow.length);
for (const r of overflow) console.log('OVERFLOW', r.label, r.viewport, 'scrollWidth', r.scrollWidth, 'inner', r.innerWidth);
