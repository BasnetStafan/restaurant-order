import sys, json, re
sys.path.insert(0, "/tmp/qa")
from harness import Client, staff_login, record, RESULTS

staff = staff_login()
s, u, h = staff.req("/admin")
m = re.search(r'<form[^>]*action="/admin/logout"[^>]*>(.*?)</form>', h, re.S)
form_html = m.group(0) if m else "FORM NOT FOUND"
has_csrf_field = 'name="csrf_token"' in form_html
record("L0", "logout form carries csrf_token field", "present",
       "present" if has_csrf_field else "ABSENT", has_csrf_field)

# POST exactly what the browser sends from that form: no fields at all
s, u, h = staff.req("/admin/logout", {})
record("L1", "POST /admin/logout (as the form sends it)", "303 + session ended",
       f"status {s}", s in (301, 302, 303))
s, u, h = staff.req("/admin")
still_in = "Dashboard" in h
record("L2", "session after logout attempt", "login form shown",
       "STILL SIGNED IN (dashboard)" if still_in else "signed out", not still_in)

json.dump(RESULTS, open("/tmp/qa/results_logout_repro.json", "w"), ensure_ascii=False, indent=1)
print("REPRO DONE")
