import sys, json, re
sys.path.insert(0, "/tmp/qa")
from harness import Client, staff_login, record, RESULTS

def logout_form_token(html):
    m = re.search(r'<form[^>]*action="/admin/logout"[^>]*>(.*?)</form>', html, re.S)
    if not m:
        return None, False
    tok = re.search(r'name="csrf_token" value="([^"]*)"', m.group(0))
    return (tok.group(1) if tok else None), True

for page in ("/admin/orders", "/admin/billing", "/admin/items", "/admin/staff"):
    staff = staff_login()  # fresh session per page: no cross-test logout
    s, u, h = staff.req(page)
    tok, form_found = logout_form_token(h)
    record("L6", f"logout token present on {page}", "form + token",
           f"form={form_found} token={'yes' if tok else 'NO'}",
           form_found and bool(tok))
    if tok:
        s2, u2, h2 = staff.req("/admin/logout", {"csrf_token": tok})
        s3, u3, h3 = staff.req("/admin")
        record("L7", f"logout from {page}", "signed out",
               "signed out" if "Dashboard" not in h3 else "STILL SIGNED IN",
               "Dashboard" not in h3)

json.dump(RESULTS, open("/tmp/qa/results_logout_repro3.json", "w"), ensure_ascii=False, indent=1)
print("REPRO3 DONE")
