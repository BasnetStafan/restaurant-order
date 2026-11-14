import json, re, sys
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS

STATE=json.load(open('/tmp/qa/state.json'))
TOK=STATE['tables']
SALAD=STATE['qa_salad_id']; SOLDOUT=STATE['qa_soldout_id']

def cust(token):
    c=Client(); c.req('/t/'+token); return c

def cart_rows(sess_pred):
    return psql(f"SELECT cl.id||':'||cl.menu_item_id||':'||cl.quantity||':'||cl.unit_price_yen FROM cart_lines cl JOIN table_sessions ts ON ts.id=cl.table_session_id WHERE {sess_pred} ORDER BY cl.id")

def sess_id(token_label):
    return psql(f"SELECT ts.id FROM table_sessions ts JOIN dining_tables dt ON dt.id=ts.table_id WHERE dt.label='{token_label}' AND ts.closed_at IS NULL ORDER BY ts.id DESC LIMIT 1")

# ---------- AUTH ----------
anon=Client()
s,u,h=anon.req('/admin/orders')
record('A1','Staff orders page without session','redirect to login / login form, no order data','status %s, orders-data=%s'%(s,'注文' in h or 'Orders' in h and 'Log in' not in h), ('Log in' in h) or s in (301,302,303), 'url='+u)
before=psql("SELECT count(*) FROM dining_tables WHERE label='HACK-T'")
s,u,h=anon.req('/admin/tables',{'csrf_token':'x','label':'HACK-T'})
after=psql("SELECT count(*) FROM dining_tables WHERE label='HACK-T'")
record('A2','Staff table-create POST without session','no table created',f'before={before} after={after} status={s}',before==after)
bad=Client()
s,u,h=bad.req('/t/'+'f'*64)
s2,u2,h2=bad.req('/menu')
record('A3','Forged table token (64 hex, nonexistent)','polite error, no menu access',f'entry={s} menu_status={s2} menu_has_items={"醤油ラーメン" in h2}', '醤油ラーメン' not in h2)
# inactive table: deactivate QA-TD then try entry, reactivate after
S=staff_login()
sid_td=psql("SELECT id FROM dining_tables WHERE label='QA-TD'")
s,u,h=S.req('/admin/tables'); tok=S.csrf(h)
S.req(f'/admin/tables/{sid_td}/active',{'csrf_token':tok,'active':'false'})
inact=Client(); s,u,h=inact.req('/t/'+TOK['QA-TD'])
record('A4','Inactive table token entry','polite refusal, no menu',f'status={s} menu_link={"/menu" in h and "メニュー" in h}', '商品' not in h and s==200)
s,u,h=S.req('/admin/tables'); tok=S.csrf(h)
S.req(f'/admin/tables/{sid_td}/active',{'csrf_token':tok,'active':'true'})

# ---------- IDOR ----------
A=cust(TOK['QA-TA']); B=cust(TOK['QA-TB'])
sa=sess_id('QA-TA'); sb=sess_id('QA-TB')
s,u,h=A.req('/item/1')
tok=A.csrf(h)
s,u,h=A.req('/item/1/add',{'csrf_token':tok,'quantity':'1','opt_1':'2','opt_2':'5','note':''})
rowsA=cart_rows(f"ts.id={sa}")
lineA=rowsA.split(':')[0] if rowsA else ''
record('SETUP-A','A adds ramen+大盛り+激辛','cart line total unit 1050',rowsA, rowsA.endswith(':1050'))
s,u,h=B.req('/cart')
record('I1','B cart must not contain A items','no ramen line in B cart',f'B cart has ramen={"醤油ラーメン" in h}', '醤油ラーメン' not in h)
s,u,h=B.req('/cart'); tokB=B.csrf(h)
s,u,h=B.req('/cart/line',{'csrf_token':tokB,'line_id':lineA,'quantity':'9'})
rowsA2=cart_rows(f"ts.id={sa}")
record('I2','B tampers A cart line quantity via line_id','A line unchanged (qty 1)',f'A rows after={rowsA2}', rowsA2==rowsA)
# A places the order
s,u,h=A.req('/cart'); tok=A.csrf(h)
s,u,h=A.req('/order',{'csrf_token':tok})
oid=psql(f"SELECT id FROM orders WHERE table_session_id={sa} ORDER BY id DESC LIMIT 1")
record('SETUP-A2','A places order','order row created',f'order_id={oid}', bool(oid))
s,u,h=B.req('/orders')
record('I3','B order history must not list A order','A order absent',f'B /orders mentions order {oid}={"#"+oid in h or "注文番号" in h and oid in h}', oid not in h)
s,u,h=B.req('/cart'); tokB=B.csrf(h)
s,u,h=B.req(f'/orders/{oid}/reorder',{'csrf_token':tokB})
rowsB=cart_rows(f"ts.id={sb}")
record('I4','B reorders A order id (IDOR)','refused, B cart stays empty',f'status={s} B rows={rowsB!r}', rowsB=='')
s,u,h=B.req('/bill')
record('I5','B bill page must not show A total','no ¥1,050 on B bill',f'B bill has 1,050={"1,050" in h or "1050" in h}', ('1,050' not in h and '1050' not in h))
# customer hitting staff billing pay
pay_before=psql("SELECT count(*) FROM payments")
s,u,h=A.req('/cart'); tok=A.csrf(h)
s,u,h=A.req(f'/admin/billing/{sa}/pay',{'csrf_token':tok,'method':'cash','amount_yen':'1050'})
pay_after=psql("SELECT count(*) FROM payments")
record('I6','Customer session POSTs staff billing pay','no payment recorded',f'payments {pay_before}->{pay_after} status={s}', pay_before==pay_after)

# takeout IDOR: order with phone P1, lookup with wrong phone
T=Client(); T.req('/takeout')
s,u,h=T.req('/takeout/item/2'); tok=T.csrf(h)
s,u,h=T.req('/takeout/item/2/add',{'csrf_token':tok,'quantity':'1','note':''})
s,u,h=T.req('/takeout/cart'); tok=T.csrf(h)
s,u,h=T.req('/takeout/checkout',{'csrf_token':tok,'name':'QA太郎','phone':'09011112222','payment_method':'pickup'})
pickup=psql("SELECT pickup_number FROM orders WHERE customer_phone='09011112222' ORDER BY id DESC LIMIT 1")
record('SETUP-T','Takeout pay-at-pickup order','pickup number issued',f'pickup={pickup}', bool(pickup))
W=Client(); W.req('/takeout')
s,u,h=W.req('/takeout/status',{'pickup':pickup,'phone':'09099998888'})
record('I7','Takeout status with WRONG phone','no order details leaked',f'status={s} shows_cola={"コーラ" in h} shows_name={"QA太郎" in h}', 'コーラ' not in h and 'QA太郎' not in h)
s,u,h=W.req('/takeout/status',{'pickup':pickup,'phone':''})
record('I8','Takeout status with EMPTY phone','no order details leaked',f'status={s} shows_cola={"コーラ" in h}', 'コーラ' not in h)
s,u,h=W.req('/takeout/status',{'pickup':pickup,'phone':'09011112222'})
record('I9','Takeout status with CORRECT phone','order details shown',f'status={s} shows_cola={"コーラ" in h}', 'コーラ' in h)
STATE['qa_takeout_pickup']=pickup
json.dump(STATE,open('/tmp/qa/state.json','w'))
json.dump(RESULTS,open('/tmp/qa/results_b1.json','w'),ensure_ascii=False,indent=1)
print('BATTERY1 DONE', len(RESULTS),'tests, FAILs:', [r['id'] for r in RESULTS if r['result']=='FAIL'])
