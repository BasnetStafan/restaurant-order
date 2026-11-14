import sys, json, re
sys.path.insert(0, "/tmp/qa")
from harness import Client, staff_login, psql, record, RESULTS, STATE

staff = staff_login()
SALAD = int(STATE["qa_salad_id"])

s, u, h = staff.req("/admin/tables")
tok = staff.csrf(h)
s, u, h = staff.req("/admin/tables", {"csrf_token": tok, "label": "QA-TG"})
known = set(STATE["tables"].values())
found = [t for t in re.findall(r"/t/([0-9a-f]{64})", h) if t not in known]
if not found:
    s, u, h = staff.req("/admin/tables")
    found = [t for t in re.findall(r"/t/([0-9a-f]{64})", h) if t not in known]
token_tg = found[0]
STATE["tables"]["QA-TG"] = token_tg
json.dump(STATE, open("/tmp/qa/state.json", "w"))

cust = Client()
cust.req("/t/" + token_tg)
def add(item, qty, extra=None):
    s, u, h = cust.req(f"/item/{item}")
    t = cust.csrf(h)
    data = {"quantity": str(qty), "csrf_token": t}
    if extra: data.update(extra)
    return cust.req(f"/item/{item}/add", data)

add(1, 2, {"opt_1": "2", "opt_2": "5"})   # ramen 900 +100 +50 = 1050 x2
add(SALAD, 1, {"opt_2": "3"})              # salad 500 @8% (辛さ group attached: 甘口 +0)
add(2, 3)                                  # cola 300 x3
s, u, h = cust.req("/cart")
tok = cust.csrf(h)
s, u, h = cust.req("/order", {"csrf_token": tok})
oid = psql("SELECT id FROM orders ORDER BY id DESC LIMIT 1")
total = psql(f"SELECT total_yen FROM orders WHERE id = {oid}")
linesum = psql(f"SELECT coalesce(sum(line_total_yen),0) FROM order_items WHERE order_id = {oid}")
record("FR2", "mixed basket total after fixes (salad w/ required option)",
       "3500", f"order {oid} total={total} lines={linesum}",
       total == "3500" and linesum == "3500")

json.dump(RESULTS, open("/tmp/qa/results_retest3b.json", "w"), ensure_ascii=False, indent=1)
print("RETEST3B DONE")
