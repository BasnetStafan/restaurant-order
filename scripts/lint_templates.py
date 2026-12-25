#!/usr/bin/env python3
"""Static guards for defect classes that compile and render fine
but break in use (admin usage hunt, 2026-12-05). Run by
scripts/check.sh; exits 1 on any finding.

G1  An htmx form (hx-post / hx-get) carrying an inline
    onsubmit confirm: htmx sends the request whatever the
    confirm returns, so declining changes nothing. Use
    hx-confirm (or the htmx:confirm hook in admin.js).
G2  A template value interpolated inside an inline JS string
    (on*="...'{{ x }}'..."): a quote in the value breaks the
    handler and the action runs unconfirmed. Use hx-confirm
    or a data attribute.
G3  hx-disabled-elt="find ..." on a form whose submit button
    lives outside it (button form="<id>"): "find" searches
    inside the form only, so nothing disables in flight.
G5  An inline confirm() in any on* handler: the shared
    pattern is data-confirm on the submit button (plain forms)
    or hx-confirm (htmx forms), with catalogue text (PD-16).
G4  A catalogue string with two or more {} placeholders
    filled with String::replace("{}", ..): replace fills
    every slot with the first value. Use replacen(.., 1).
G6  Any confirm( call in our own JavaScript or templates
    (UX-X2, UW1-59): confirmations use the shared confirm
    sheet (data-confirm / hx-confirm plus the detail, action
    and tone attributes), never the browser's box.
G7  Latin-letter words in visible template text or in a
    user-facing attribute (placeholder, aria-label, title,
    alt, the confirm-sheet texts ...), outside {{ }} and
    {% %} (UX-X1, README section 1.6 T1): every string comes
    from a text catalogue. Product and protocol names on the
    copy guide's allowlist (docs/COPY_GUIDE.md section 5) and
    the few format examples listed in G7_EXEMPT pass.
"""
import pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
findings = []

FORM_TAG = re.compile(r"<form\b[^>]*>", re.S)
TEMPLATES = sorted((ROOT / "views").rglob("*.html"))
# A form's external submit button is often in another partial
# (the register action bar), so collect them across all files.
external_forms = set()
for path in TEMPLATES:
    external_forms |= set(re.findall(r'<button\b[^>]*\bform="([^"{]+)"', path.read_text(encoding="utf-8")))
for path in TEMPLATES:
    text = path.read_text(encoding="utf-8")
    rel = path.relative_to(ROOT)
    for m in FORM_TAG.finditer(text):
        tag = m.group(0)
        line = text.count("\n", 0, m.start()) + 1
        is_htmx = re.search(r"\bhx-(post|get)=", tag)
        if is_htmx and re.search(r'\bonsubmit="[^"]*confirm\(', tag):
            findings.append(f"G1 {rel}:{line} htmx form with inline onsubmit confirm (use hx-confirm)")
        form_id = re.search(r'\bid="([^"{]+)"', tag)
        if (form_id and form_id.group(1) in external_forms
                and re.search(r'\bhx-disabled-elt="find\b', tag)):
            findings.append(f"G3 {rel}:{line} hx-disabled-elt=\"find ...\" but the submit button is outside the form")
    for m in re.finditer(r'\bon[a-z]+="[^"]*\bconfirm\(', text):
        line = text.count("\n", 0, m.start()) + 1
        findings.append(f"G5 {rel}:{line} inline confirm() (use data-confirm or hx-confirm)")
    for m in re.finditer(r'\bon[a-z]+="[^"]*\'[^\'"]*\{\{[^"]*"', text):
        line = text.count("\n", 0, m.start()) + 1
        findings.append(f"G2 {rel}:{line} template value inside an inline JS string")

# G6 (UX-X2): no browser confirm box anywhere. Every
# confirmation is the shared confirm sheet; the vendored
# htmx bundle is not ours and its own confirm path is
# intercepted at htmx:confirm.
CONFIRM_CALL = re.compile(r"\bconfirm\s*\(")
OWN_JS = sorted(p for p in (ROOT / "views/assets/js").glob("*.js") if not p.name.endswith(".min.js"))
for path in OWN_JS + TEMPLATES:
    text = path.read_text(encoding="utf-8")
    for m in CONFIRM_CALL.finditer(text):
        line = text.count("\n", 0, m.start()) + 1
        findings.append(f"G6 {path.relative_to(ROOT)}:{line} confirm() call (use the confirm sheet)")

catalogue = (ROOT / "app/src/staff_text.rs").read_text(encoding="utf-8")
multi = set()
for m in re.finditer(r"\b([a-z0-9_]+):\s*p\(\s*\"((?:[^\"\\]|\\.)*)\"", catalogue):
    if m.group(2).count("{}") >= 2:
        multi.add(m.group(1))
if multi:
    pattern = re.compile(r"\.(" + "|".join(sorted(multi)) + r")\s*\.replace\(\s*\"\{\}\"")
    for path in sorted((ROOT / "app/src").rglob("*.rs")):
        text = path.read_text(encoding="utf-8")
        for m in pattern.finditer(text):
            line = text.count("\n", 0, m.start()) + 1
            findings.append(f"G4 {path.relative_to(ROOT)}:{line} '{m.group(1)}' has 2+ placeholders; use replacen(.., 1)")

# G7 (UX-X1): no hard-coded English in templates.
G7_ALLOW = {"Timmur", "CloudPRNT", "Star", "mC", "Print", "TCP", "MAC", "IP", "QR", "CSV",
            "PDF", "JST", "ID", "URL", "X", "Z", "EN", "JA", "HTTPS", "VPS", "HTML"}
# Whole values that are format examples or marks, not words:
# the printer MAC example, the invoice-number example, the
# login medallion's initial, the takeout pickup-number
# example, and the language switch's own name for English.
G7_EXEMPT = {"00:11:62:0D:82:98", "T1234567890123", "T", "T-001", "English"}
G7_ATTRS = re.compile(r"^(placeholder|aria-label|title|alt|data-label|data-confirm(?!-tone$)[a-z-]*|"
                      r"hx-confirm|data-[a-z-]*text[a-z-]*|data-[a-z-]*-label|data-[a-z-]*-template|"
                      r"data-pad-[a-z]+)$")
G7_JINJA = re.compile(r"\{\{.*?\}\}|\{%.*?%\}|\{#.*?#\}", re.S)


def g7_words(value):
    import html as _html
    plain = _html.unescape(G7_JINJA.sub(" ", value))
    return [w for w in re.findall(r"[A-Za-z][A-Za-z'’-]*", plain) if w not in G7_ALLOW]


for path in TEMPLATES:
    if "assets" in path.parts:
        continue
    text = path.read_text(encoding="utf-8")
    rel = path.relative_to(ROOT)
    # Blank out script and style bodies and template comments,
    # keeping offsets for line numbers.
    masked = re.sub(r"(?is)<(script|style)\b.*?</\1>|\{#.*?#\}|<!--.*?-->",
                    lambda m: re.sub(r"[^\n]", " ", m.group(0)), text)
    pos = 0
    for m in re.finditer(r"<[A-Za-z/!](?:\{\{.*?\}\}|\{%.*?%\}|\"[^\"]*\"|'[^']*'|[^>])*>", masked, re.S):
        between = masked[pos:m.start()]
        stripped = G7_JINJA.sub(" ", between).strip()
        if stripped and stripped not in G7_EXEMPT and g7_words(between):
            line = text.count("\n", 0, pos + len(between) - len(between.lstrip())) + 1
            findings.append(f"G7 {rel}:{line} hard-coded text {stripped[:60]!r} (use the catalogue)")
        for am in re.finditer(r'\s([a-zA-Z][a-zA-Z0-9-]*)="([^"]*)"', m.group(0)):
            name, value = am.group(1), am.group(2)
            if G7_ATTRS.match(name) and value.strip() not in G7_EXEMPT and g7_words(value):
                line = text.count("\n", 0, m.start()) + 1
                findings.append(f"G7 {rel}:{line} hard-coded {name}={value[:60]!r} (use the catalogue)")
        pos = m.end()
    tail = masked[pos:]
    if G7_JINJA.sub(" ", tail).strip() and g7_words(tail):
        line = text.count("\n", 0, pos) + 1
        findings.append(f"G7 {rel}:{line} hard-coded text at end of file (use the catalogue)")

for f in findings:
    print(f)
print(f"lint_templates: {len(findings)} finding(s)")
sys.exit(1 if findings else 0)
