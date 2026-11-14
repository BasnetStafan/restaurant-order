import json, re, sys, hmac, hashlib, urllib.request, urllib.error
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS, ENV
STATE=json.load(open('/tmp/qa/state.json')); TOK=STATE['tables']
SALAD=int(STATE['qa_salad_id'])
S=staff_login()
def advance(oid):
    s,u,h=S.req('/admin/orders')
    m=re.search(r'action="/admin/orders/%d/advance".*?name="to" value="([^"]+)"'%oid,h,re.S)
    if not m: return None
    tok=S.csrf(h)
    s,u,h=S.req(f'/admin/orders/{oid}/advance',{'csrf_token':tok,'to':m.group(1)})
    return psql(f"SELECT status FROM orders WHERE id={oid}")
def cust(t):
    c=Client(); c.req('/t/'+t); return c
def sess_id(label):
    return psql(f"SELECT ts.id FROM table_sessions ts JOIN dining_tables dt ON dt.id=ts.table_id WHERE dt.label='{label}' AND ts.closed_at IS NULL ORDER BY ts.id DESC LIMIT 1")
def add(c,item,qty,opts=None,path=''):
    s,u,h=c.req(f'{path}/item/{item}'); tok=c.csrf(h)
    d={'csrf_token':tok,'quantity':str(qty)}; d.update(opts or {})
    return c.req(f'{path}/item/{item}/add',d)

D=cust(TOK['QA-TD']); sd=sess_id('QA-TD')
oid=psql(f"SELECT id FROM orders WHERE table_session_id={sd} AND status='placed' ORDER BY id LIMIT 1")
seq=[psql(f"SELECT status FROM orders WHERE id={oid}")]
for i in range(3): seq.append(advance(int(oid)))
record('N1','Kitchen advance lifecycle (dine-in, to-field contract)','placed->cooking->ready->served',f'seq={seq}', seq==['placed','cooking','ready','served'])
# cancel the OTHER placed order on this session (from N1d attempt)
oid2=psql(f"SELECT id FROM orders WHERE table_session_id={sd} AND status='placed' ORDER BY id DESC LIMIT 1")
if oid2:
    s,u,h=S.req('/admin/orders'); tok=S.csrf(h)
    S.req(f'/admin/orders/{oid2}/cancel',{'csrf_token':tok,'reason':'QA cancel test'})
    st=psql(f"SELECT status FROM orders WHERE id={oid2}")
    record('N1d','Staff cancels order (with reason)','cancelled',f'status={st}', st=='cancelled')
    s,u,h=S.req('/admin/orders'); tok=S.csrf(h)
    r=S.req(f'/admin/orders/{oid2}/advance',{'csrf_token':tok,'to':'cooking'})
    st2=psql(f"SELECT status FROM orders WHERE id={oid2}")
    record('N1e','Advance a CANCELLED order','refused; stays cancelled',f'http={r[0]} status={st2}', st2=='cancelled')
    r=S.req(f'/admin/orders/{oid}/advance',{'csrf_token':tok,'to':'placed'})
    st3=psql(f"SELECT status FROM orders WHERE id={oid}")
    record('N1f','Advance with WRONG target state (served->placed)','refused; stays served',f'http={r[0]} status={st3}', st3=='served')
# N2 takeout lifecycle with to-field
toid=psql("SELECT id FROM orders WHERE customer_phone='09055556666' ORDER BY id DESC LIMIT 1")
tseq=[psql(f"SELECT status FROM orders WHERE id={toid}")]
for i in range(3): tseq.append(advance(int(toid)))
record('N2','Takeout lifecycle','placed->cooking->ready->picked_up',f'seq={tseq}', tseq==['placed','cooking','ready','picked_up'])
T=Client(); T.req('/takeout')
s,u,h=T.req('/takeout/status'); tok=T.csrf(h)
s,u,h=T.req('/takeout/status',{'csrf_token':tok,'pickup':psql(f"SELECT pickup_number FROM orders WHERE id={toid}"),'phone':'09055556666'})
record('N2b','Status page reflects picked_up','completion wording shown',f'body_has={"お渡し" in h or "完了" in h}', ('お渡し' in h) or ('完了' in h))
# invalid payment_method coercion probe
T9=Client(); T9.req('/takeout')
add(T9,2,1,path='/takeout')
s,u,h=T9.req('/takeout/cart'); tok=T9.csrf(h)
n0=psql("SELECT count(*) FROM orders WHERE customer_phone='09066667777'")
s,u,h=T9.req('/takeout/checkout',{'csrf_token':tok,'name':'QA変','phone':'09066667777','payment_method':'bogus'})
n1=psql("SELECT count(*) FROM orders WHERE customer_phone='09066667777'")
pm=psql("SELECT payment_method FROM orders WHERE customer_phone='09066667777' ORDER BY id DESC LIMIT 1")
record('P16c','Checkout with payment_method=bogus on a FULL cart','refused; no order',f'orders {n0}->{n1} method={pm}', n0==n1)
# N3 prepay with correct value 'komoju'
T2=Client(); T2.req('/takeout')
add(T2,SALAD,1,path='/takeout'); add(T2,2,1,path='/takeout')
s,u,h=T2.req('/takeout/cart'); tok=T2.csrf(h)
s,u,h=T2.req('/takeout/checkout',{'csrf_token':tok,'name':'QA前払','phone':'09077778888','payment_method':'komoju'})
poid=psql("SELECT id FROM orders WHERE customer_phone='09077778888' ORDER BY id DESC LIMIT 1")
ost=psql(f"SELECT status FROM orders WHERE id={poid}")
pay=psql(f"SELECT id||'/'||amount_yen||'/'||status||'/'||COALESCE(komoju_session_id,'-') FROM payments WHERE order_id={poid} ORDER BY id DESC LIMIT 1")
record('N3a','Prepay (komoju) checkout','order awaiting_payment; payment pending 800 w/ session',f'order={poid} status={ost} payment={pay}', ost=='awaiting_payment' and '/800/pending/' in pay)
s,u,h=S.req('/admin/orders')
vis_default=('QA前払' in h)
record('N3b','Prepay order absent from default kitchen queue','not listed by default',f'visible={vis_default}', not vis_default)
pid,ksess=pay.split('/')[0],pay.split('/')[3]
def webhook(payload):
    body=json.dumps(payload).encode()
    sig=hmac.new(ENV['KOMOJU_WEBHOOK_SECRET'].encode(),body,hashlib.sha256).hexdigest()
    q=urllib.request.Request('http://127.0.0.1:3200/webhooks/komoju',data=body,headers={'Content-Type':'application/json','X-Komoju-Signature':sig},method='POST')
    try:
        r=urllib.request.urlopen(q); return r.status
    except urllib.error.HTTPError as e: return e.code
code=webhook({'id':'evt_qa_prepay2','type':'payment.captured','data':{'id':'pay_pp2','status':'captured','total':800,'external_order_num':pid,'session_id':ksess}})
ost2=psql(f"SELECT status FROM orders WHERE id={poid}")
jobs=psql(f"SELECT count(*) FROM print_jobs WHERE order_id={poid}")
s,u,h=S.req('/admin/orders')
record('N3c','Capture releases prepay order to kitchen','placed + print job + listed',f'http={code} status={ost2} jobs={jobs} listed={"QA前払" in h}', ost2=='placed' and int(jobs or 0)>=1 and 'QA前払' in h)
STATE['qa_prepay_order']=poid
json.dump(STATE,open('/tmp/qa/state.json','w'))
json.dump(RESULTS,open('/tmp/qa/results_b5b.json','w'),ensure_ascii=False,indent=1)
print('B5B DONE FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
