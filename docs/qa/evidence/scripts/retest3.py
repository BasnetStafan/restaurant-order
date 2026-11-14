import sys, json, re
sys.path.insert(0, "/tmp/qa")
from harness import Client, staff_login, psql, record, RESULTS, STATE, BASE

staff = staff_login()
SALAD = int(STATE["qa_salad_id"])

# fresh table QA-TF, token captured from the create POST response
s, u, h = staff.req("/admin/tables")
tok = staff.csrf(h)
s, u, h = staff.req("/admin/tables", {"csrf_token": tok, "label": "QA-TF"})
known = set(STATE["tables"].values())
found = [t for t in re.findall(r"/t/([0-9a-f]{64})", h) if t not in known]
if not found:
    s, u, h = staff.req("/admin/tables")
    found = [t for t in re.findall(r"/t/([0-9a-f]{64})", h) if t not in known]
record("FR", "QA-TF table token captured", "token", found[0][:8] + "…" if found else "NONE", bool(found))
token_tf = found[0]
STATE["tables"]["QA-TF"] = token_tf
json.dump(STATE, open("/tmp/qa/state.json", "w"))

cust = Client()
cust.req("/t/" + token_tf)
def add(item, qty, extra=None):
    s, u, h = cust.req(f"/item/{item}")
    t = cust.csrf(h)
    data = {"quantity": str(qty), "csrf_token": t}
    if extra: data.update(extra)
    return cust.req(f"/item/{item}/add", data)

add(1, 2, {"opt_1": "2", "opt_2": "5"})   # ramen +大盛り+激辛 = 1050 x2
add(SALAD, 1)                              # 500 @8%
add(2, 3)                                  # cola 300 x3
s, u, h = cust.req("/cart")
tok = cust.csrf(h)
s, u, h = cust.req("/order", {"csrf_token": tok})
oid = psql("SELECT id FROM orders ORDER BY id DESC LIMIT 1")
total = psql(f"SELECT total_yen FROM orders WHERE id = {oid}")
linesum = psql(f"SELECT coalesce(sum(line_total_yen),0) FROM order_items WHERE order_id = {oid}")
record("FR", "mixed basket total after fixes", "3500", f"order {oid} total={total} lines={linesum}",
       total == "3500" and linesum == "3500")

# billing flash regression: request bill, over-amount pay -> flash once
s, u, h = cust.req("/bill")
tok = cust.csrf(h)
s, u, h = cust.req("/bill/request", {"csrf_token": tok})
s, u, h = cust.req("/bill")
tok = cust.csrf(h)
s, u, h = cust.req("/bill/pay", {"amount_yen": "999999", "csrf_token": tok})
first = "金額は1円以上" in h
s, u, h = cust.req("/bill")
second = "金額は1円以上" in h
record("FR", "bill notice via one-shot flash", "shown once", f"first={first} second={second}",
       first and not second)

json.dump(RESULTS, open("/tmp/qa/results_retest3.json", "w"), ensure_ascii=False, indent=1)
print("RETEST3 DONE", sum(1 for r in RESULTS if r["result"] == "PASS"), "/", len(RESULTS))
