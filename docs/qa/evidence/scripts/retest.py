import sys, json, urllib.request, urllib.error
sys.path.insert(0, "/tmp/qa")
from harness import Client, staff_login, psql, record, RESULTS, STATE, BASE, ENV

staff = staff_login()
QA_SALAD = int(STATE["qa_salad_id"])
COLA = 2

def headers_of(client, path):
    try:
        r = client.op.open(BASE + path)
        return r.status, {k.lower() for k in r.headers.keys()}
    except urllib.error.HTTPError as e:
        return e.code, {k.lower() for k in e.headers.keys()}

# R1 headers on all surfaces
for path, client in (("/", Client()), ("/takeout", Client()), ("/admin", staff)):
    st, names = headers_of(client, path)
    need = {"content-security-policy", "x-content-type-options", "x-frame-options", "referrer-policy"}
    record("R1", f"security headers {path}", "all 4 present", f"status {st}", need <= names)

# R2 session rotation on login (raw compare)
c = Client()
s, u, h = c.req("/admin")
before = [ck.value for ck in c.cj if ck.name == "staff_session"]
tok = c.csrf(h)
s, u, h = c.req("/admin", {"csrf_token": tok, "email": ENV["STAFF_EMAIL"], "password": ENV["STAFF_PASSWORD"]})
after = [ck.value for ck in c.cj if ck.name == "staff_session"]
record("R2", "session id rotates on login", "cookie value changes",
       "changed" if before and after and before[0] != after[0] else "UNCHANGED",
       bool(before) and bool(after) and before[0] != after[0])

# takeout helpers
def takeout_order(phone):
    cl = Client()
    s, u, h = cl.req("/takeout")
    tok = cl.csrf(h)
    s, u, h = cl.req("/takeout/item/2/add", {"quantity": "1", "csrf_token": tok})
    tok = cl.csrf(h)
    s, u, h = cl.req("/takeout/checkout",
                     {"name": "QA再検証", "phone": phone, "payment_method": "pickup", "csrf_token": tok})
    import re as _re
    m = _re.search(r"pickup=(T-\d+)", u)
    return m.group(1) if m else None

def lookup(cl, pickup, phone):
    s, u, h = cl.req("/takeout/status")
    tok = cl.csrf(h)
    s, u, h = cl.req("/takeout/status", {"pickup": pickup, "phone": phone, "csrf_token": tok})
    return h

# R4 history gating
P3 = "09077770003"
pickup3 = takeout_order(P3)
record("R4", "setup: takeout order placed", "pickup issued", str(pickup3), pickup3 is not None)
cl = Client()
b = lookup(cl, "T-999", P3)
record("R4", "history hidden on failed lookup", "pickup absent", "absent" if pickup3 not in b else "LEAK",
       pickup3 not in b)
b = lookup(cl, pickup3, P3)
record("R4", "correct lookup shows the order", "pickup shown", "shown" if pickup3 in b else "missing",
       pickup3 in b)

# R3 throttle
P4 = "09077770004"
pickup4 = takeout_order(P4)
cl2 = Client()
for _ in range(5):
    lookup(cl2, "T-998", P4)
b = lookup(cl2, pickup4, P4)
record("R3", "lookup throttled after 5 failures", "throttle message",
       "throttled" if "試行が続いています" in b else "NOT throttled",
       "試行が続いています" in b)

# R5/R6 dine-in note + quantity
cust = Client()
cust.req("/t/" + STATE["tables"]["QA-TA"])
s, u, h = cust.req("/")  # menu page in table context holds add forms? use item page
s, u, h = cust.req(f"/item/{COLA}")
tok = cust.csrf(h)
s, u, h = cust.req(f"/item/{COLA}/add", {"quantity": "1", "note": "x" * 5000, "csrf_token": tok})
record("R5", "5000-char note refused", "note-length message", "shown" if "200文字以内" in h else "absent",
       "200文字以内" in h)
s, u, h = cust.req(f"/item/{COLA}")
tok = cust.csrf(h)
s, u, h = cust.req(f"/item/{COLA}/add", {"quantity": "abc", "csrf_token": tok})
record("R6", "quantity=abc refused", "range message", "shown" if "数量は1〜20" in h else "absent",
       "数量は1〜20" in h)

# R7 bogus payment method
c3 = Client()
s, u, h = c3.req("/takeout")
tok = c3.csrf(h)
s, u, h = c3.req("/takeout/item/2/add", {"quantity": "1", "csrf_token": tok})
before_orders = int(psql("SELECT count(*) FROM orders WHERE channel = 'takeout'"))
tok = c3.csrf(h)
s, u, h = c3.req("/takeout/checkout",
                 {"name": "QA", "phone": "09077770009", "payment_method": "bogus", "csrf_token": tok})
after_orders = int(psql("SELECT count(*) FROM orders WHERE channel = 'takeout'"))
record("R7", "bogus payment_method refused, no order", "error + count unchanged",
       f"orders {before_orders}->{after_orders}",
       "お支払い方法を選択" in h and after_orders == before_orders)

# R8 corrupt image refused
before_img = psql(f"SELECT coalesce(image_path, 'NULL') FROM menu_items WHERE id = {QA_SALAD}")
s, u, h = staff.req(f"/admin/items/{QA_SALAD}/edit")
tok = staff.csrf(h)
bnd = "----QABOUND"
body = f"--{bnd}\r\nContent-Disposition: form-data; name=\"csrf_token\"\r\n\r\n{tok}\r\n".encode()
body += f"--{bnd}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"x.png\"\r\nContent-Type: image/png\r\n\r\n".encode()
body += b"\x89PNG\r\n\x1a\n" + b"garbage-body-not-an-image" + b"\r\n"
body += f"--{bnd}--\r\n".encode()
req = urllib.request.Request(BASE + f"/admin/items/{QA_SALAD}/image", data=body, method="POST")
req.add_header("Content-Type", f"multipart/form-data; boundary={bnd}")
req.add_header("Cookie", "; ".join(f"{ck.name}={ck.value}" for ck in staff.cj))
try:
    resp = staff.op.open(req); resp.read()
except urllib.error.HTTPError as e:
    e.read()
after_img = psql(f"SELECT coalesce(image_path, 'NULL') FROM menu_items WHERE id = {QA_SALAD}")
record("R8", "corrupt image refused", "image_path unchanged", f"{before_img} -> {after_img}",
       after_img == before_img)

# R9 bill ?message= ignored
cust9 = Client()
cust9.req("/t/" + STATE["tables"]["QA-TE"])
s, u, h = cust9.req("/bill?message=QA-INJECTED-TEXT-12345")
record("R9", "bill ?message= ignored", "injected text absent",
       "absent" if "QA-INJECTED-TEXT-12345" not in h else "RENDERED",
       "QA-INJECTED-TEXT-12345" not in h)

json.dump(RESULTS, open("/tmp/qa/results_retest.json", "w"), ensure_ascii=False, indent=1)
print("RETEST DONE", sum(1 for r in RESULTS if r["result"] == "PASS"), "/", len(RESULTS))
