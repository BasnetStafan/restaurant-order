import sys, json, re
sys.path.insert(0, "/tmp/qa")
from harness import Client, staff_login, psql, record, RESULTS, STATE

staff = staff_login()

# --- Favourites removal: no heart UI anywhere on the customer surface
cust = Client()
cust.req("/t/" + STATE["tables"]["QA-TA"])
pages = {}
for name, path in (("dine-in menu", "/"), ("dine-in item", "/item/1"), ("takeout menu", "/takeout"), ("takeout item", "/takeout/item/1")):
    s, u, h = cust.req(path)
    bad = ("favorite" in h) or ("favourite" in h) or ("M20.84 4.61" in h)
    record("FV", f"no favourites UI on {name}", "absent", "FOUND" if bad else "absent", not bad)

# POST to the old path with a valid token -> 404 (route gone)
s, u, h = cust.req("/takeout")
tok = cust.csrf(h)
s, u, h = cust.req("/favourites/1", {"csrf_token": tok})
record("FV", "POST /favourites/1", "404", f"status {s}", s == 404)

# --- Full order flow still completes (fresh table, plain ramen x2 = 1800)
s, u, h = staff.req("/admin/tables")
tok = staff.csrf(h)
s, u, h = staff.req("/admin/tables", {"csrf_token": tok, "label": "QA-TH"})
known = set(STATE["tables"].values())
found = [t for t in re.findall(r"/t/([0-9a-f]{64})", h) if t not in known]
if not found:
    s, u, h = staff.req("/admin/tables")
    found = [t for t in re.findall(r"/t/([0-9a-f]{64})", h) if t not in known]
token_th = found[0]
STATE["tables"]["QA-TH"] = token_th
json.dump(STATE, open("/tmp/qa/state.json", "w"))
c2 = Client()
c2.req("/t/" + token_th)
s, u, h = c2.req("/item/1")
tok = c2.csrf(h)
s, u, h = c2.req("/item/1/add", {"quantity": "2", "opt_1": "1", "opt_2": "3", "csrf_token": tok})
s, u, h = c2.req("/cart")
tok = c2.csrf(h)
s, u, h = c2.req("/order", {"csrf_token": tok})
oid = psql("SELECT id FROM orders ORDER BY id DESC LIMIT 1")
total = psql(f"SELECT total_yen FROM orders WHERE id = {oid}")
status = psql(f"SELECT status FROM orders WHERE id = {oid}")
record("FV", "full dine-in order flow after removal", "placed, total 1800",
       f"order {oid} status={status} total={total}", status == "placed" and total == "1800")

# --- Logout regression (HTTP level): token from the rendered form, session ends
st2 = staff_login()
s, u, h = st2.req("/admin/orders")
m = re.search(r'<form[^>]*action="/admin/logout"[^>]*>(.*?)</form>', h, re.S)
tok = re.search(r'name="csrf_token" value="([^"]+)"', m.group(0)).group(1)
s, u, h = st2.req("/admin/logout", {"csrf_token": tok})
s, u, h = st2.req("/admin")
record("LG", "logout regression: login -> POST logout -> login form",
       "signed out", "signed out" if "Dashboard" not in h else "STILL IN", "Dashboard" not in h)

# --- Staff pages now load style.css (not design.css) and only admin.js (+htmx)
s, u, h = staff.req("/admin")
record("CSS", "staff layout loads style.css + admin.css, no design.css, no app.js",
       "style.css in, design/app.js out",
       "ok" if ("style.css" in h and "design.css" not in h and "assets/js/app.js" not in h) else "WRONG SET",
       "style.css" in h and "design.css" not in h and "assets/js/app.js" not in h)
anon = Client()
s, u, h = anon.req("/admin")
record("CSS", "login page loads style.css + admin.js",
       "style.css + admin.js",
       "ok" if ("style.css" in h and "assets/js/admin.js" in h and "design.css" not in h) else "WRONG SET",
       "style.css" in h and "assets/js/admin.js" in h and "design.css" not in h)

json.dump(RESULTS, open("/tmp/qa/results_verify_all.json", "w"), ensure_ascii=False, indent=1)
print("VERIFY DONE", sum(1 for r in RESULTS if r["result"] == "PASS"), "/", len(RESULTS))
