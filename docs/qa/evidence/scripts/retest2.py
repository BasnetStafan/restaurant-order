import sys, json, urllib.request, urllib.error
sys.path.insert(0, "/tmp/qa")
from harness import Client, staff_login, psql, record, RESULTS, STATE, BASE

staff = staff_login()
QA_SALAD = int(STATE["qa_salad_id"])

# R7 bogus payment method
c3 = Client()
s, u, h = c3.req("/takeout")
tok = c3.csrf(h)
s, u, h = c3.req("/takeout/item/2/add", {"quantity": "1", "csrf_token": tok})
before_orders = int(psql("SELECT count(*) FROM orders WHERE pickup_number IS NOT NULL"))
tok = c3.csrf(h)
s, u, h = c3.req("/takeout/checkout",
                 {"name": "QA", "phone": "09077770009", "payment_method": "bogus", "csrf_token": tok})
after_orders = int(psql("SELECT count(*) FROM orders WHERE pickup_number IS NOT NULL"))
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

json.dump(RESULTS, open("/tmp/qa/results_retest2.json", "w"), ensure_ascii=False, indent=1)
print("RETEST2 DONE", sum(1 for r in RESULTS if r["result"] == "PASS"), "/", len(RESULTS))
