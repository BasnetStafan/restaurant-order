"""Homepage search tags, checked over HTTP
(docs/workbooks/WORKBOOK_HOMEPAGE_SEO.md).
Usage: homepage_seo_checks.py <server> <public_base_url> <google token or ''>
Prints PASS / FAIL lines."""
import http.client, json, sys, xml.etree.ElementTree as ET
from html.parser import HTMLParser
from urllib.parse import urlsplit

SERVER, PUBLIC, TOKEN = sys.argv[1], sys.argv[2].rstrip("/"), sys.argv[3]
JA, EN = PUBLIC + "/", PUBLIC + "/?lang=en"


def get(path, **headers):
    c = http.client.HTTPConnection(urlsplit(SERVER).netloc, timeout=20)
    c.request("GET", path, headers={k.replace("_", "-"): v for k, v in headers.items()})
    r = c.getresponse()
    return r.status, r.headers, r.read()


class Head(HTMLParser):
    def __init__(self, text):
        super().__init__()
        self.lang, self.title, self.meta, self.links, self.ld = "", "", [], [], []
        self.cur = None
        self.feed(text)

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "html": self.lang = a.get("lang")
        if tag == "meta": self.meta.append((a.get("name") or a.get("property"), a.get("content")))
        if tag == "link": self.links.append((a.get("rel"), a.get("hreflang"), a.get("href")))
        if tag == "title" and not self.title: self.cur = "title"
        if tag == "script" and a.get("type") == "application/ld+json":
            self.cur = "ld"; self.ld.append("")

    def handle_endtag(self, tag): self.cur = None

    def handle_data(self, data):
        if self.cur == "title": self.title += data
        if self.cur == "ld": self.ld[-1] += data

    def all(self, name): return [v for k, v in self.meta if k == name]


def page(path, **headers): return Head(get(path, **headers)[2].decode())


def check(name, good, detail=""):
    print(("PASS " if good else "FAIL ") + name + ("" if good else f" -- {detail}"))


for path, lang, url, limit, locale in (("/", "ja", JA, 120, "ja_JP"), ("/?lang=en", "en", EN, 160, "en_US")):
    p = page(path)
    d = p.all("description")
    check(f"SEO-01 {lang}: title and one description", p.lang == lang and " | " in p.title
          and len(d) == 1 and 0 < len(d[0]) <= limit, (p.lang, p.title, d))
    canon = [h for r, _, h in p.links if r == "canonical"]
    alts = {l: h for r, l, h in p.links if r == "alternate"}
    check(f"SEO-04 {lang}: canonical and alternates", canon == [url]
          and alts == {"ja": JA, "en": EN, "x-default": JA}, (canon, alts))
    img = p.all("og:image")
    status = get(urlsplit(img[0]).path)[0] if img else 0
    check(f"SEO-05 {lang}: sharing card, picture answers 200", p.all("og:title") == [p.title]
          and p.all("og:description") == d and p.all("og:url") == [url] and p.all("og:locale") == [locale]
          and len(p.all("og:site_name")) == 1 and img[0].startswith(PUBLIC + "/") and status == 200, (img, status))
    data = json.loads(p.ld[0]) if len(p.ld) == 1 else {}
    check(f"SEO-06 {lang}: one valid Restaurant record", data.get("@type") == "Restaurant"
          and data.get("name") == p.all("og:site_name")[0] and data.get("url") == url
          and all(v not in ("", None) for v in data.values()), data)
    check(f"SEO-09 {lang}: ownership tag matches the setting",
          p.all("google-site-verification") == ([TOKEN] if TOKEN else []))

check("SEO-02 the address beats browser and remembered choice",
      page("/?lang=en", Accept_Language="ja", Cookie="guest_lang=ja").lang == "en"
      and page("/?lang=ja", Accept_Language="en", Cookie="guest_lang=en").lang == "ja")
check("SEO-02 another value is ignored", page("/?lang=fr", Accept_Language="ja").lang == "ja")
check("SEO-02 no choice is stored", "guest_lang" not in str(get("/?lang=en")[1]))
check("SEO-04 other query values do not change the canonical",
      ("canonical", None, JA) in page("/?utm_source=x").links)
for path, kind in (("/robots.txt", "text/plain"), ("/sitemap.xml", "application/xml")):
    s, h, body = get(path)
    n = "SEO-07" if "robots" in path else "SEO-08"
    check(f"{n} {path}: 200, {kind}, no cookie", s == 200 and h["content-type"].startswith(kind)
          and h["set-cookie"] is None, (s, str(h)))
    if n == "SEO-07":
        check("SEO-07 open to crawlers, names the sitemap", f"Sitemap: {PUBLIC}/sitemap.xml" in body.decode()
              and "Disallow" not in body.decode())
    else:
        locs = [e.text for e in ET.fromstring(body).iter("{http://www.sitemaps.org/schemas/sitemap/0.9}loc")]
        check("SEO-08 lists only the two homepage addresses", locs == [JA, EN], locs)
for path in ("/menu", "/takeout", "/info/none"):
    p = page(path + "?lang=en", Accept_Language="ja")
    check(f"SEO-10 {path} is unchanged and ignores ?lang=", p.lang == "ja" and not p.ld
          and not p.all("description") and not [1 for r, *_ in p.links if r in ("canonical", "alternate")])
