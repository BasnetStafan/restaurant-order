import sys, json, re
sys.path.insert(0, "/tmp/qa")
from harness import Client, staff_login, record, RESULTS

staff = staff_login()
for page in ("/admin", "/admin/orders", "/admin/items"):
    s, u, h = staff.req(page)
    m = re.search(r'<form[^>]*action="/admin/logout"[^>]*>(.*?)</form>', h, re.S)
    form_html = m.group(0) if m else "FORM NOT FOUND"
    tok = re.search(r'name="csrf_token" value="([^"]*)"', form_html)
    record("L3", f"logout form token on {page}", "non-empty token injected",
           (tok.group(1)[:8] + "…") if tok and tok.group(1) else "NONE",
           bool(tok and tok.group(1)))
    if page == "/admin" and tok:
        # browser-faithful: submit exactly the rendered form
        s2, u2, h2 = staff.req("/admin/logout", {"csrf_token": tok.group(1)})
        record("L4", "browser-faithful logout POST", "redirect (3xx)",
               f"status {s2}", s2 in (301, 302, 303))
        s3, u3, h3 = staff.req("/admin")
        record("L5", "session after browser-faithful logout", "login form",
               "signed out" if "Dashboard" not in h3 else "STILL SIGNED IN",
               "Dashboard" not in h3)

json.dump(RESULTS, open("/tmp/qa/results_logout_repro2.json", "w"), ensure_ascii=False, indent=1)
print("REPRO2 DONE")
