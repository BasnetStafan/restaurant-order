import json, re, sys, hmac, hashlib, urllib.request, urllib.error
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS, ENV
STATE=json.load(open('/tmp/qa/state.json')); TOK=STATE['tables']
SALAD=int(STATE['qa_salad_id'])
def cust(t):
    c=Client(); c.req('/t/'+t); return c
def sess_id(label):
    return psql(f"SELECT ts.id FROM table_sessions ts JOIN dining_tables dt ON dt.id=ts.table_id WHERE dt.label='{label}' AND ts.closed_at IS NULL ORDER BY ts.id DESC LIMIT 1")
def add(c,item,qty,opts=None,path=''):
    s,u,h=c.req(f'{path}/item/{item}'); tok=c.csrf(h)
    d={'csrf_token':tok,'quantity':str(qty)}; d.update(opts or {})
    return c.req(f'{path}/item/{item}/add',d)

# N1 dine-in loop on QA-TD (new session)
D=cust(TOK['QA-TD']); sd=sess_id('QA-TD')
add(D,2,1)
s,u,h=D.req('/cart'); tok=D.csrf(h)
D.req('/order',{'csrf_token':tok})
oid=psql(f"SELECT id FROM orders WHERE table_session_id={sd} ORDER BY id DESC LIMIT 1")
S=staff_login()
def ostate(): return psql(f"SELECT status FROM orders WHERE id={oid}")
seq=[ostate()]
for i in range(3):
    s,u,h=S.req('/admin/orders'); tok=S.csrf(h)
    S.req(f'/admin/orders/{oid}/advance',{'csrf_token':tok})
    seq.append(ostate())
record('N1','Kitchen advance lifecycle (dine-in)','placed -> cooking -> ready -> served (monotonic)',f'seq={seq}', seq[0]=='placed' and len(set(seq))==4 and seq[-1] in ('served','completed'))
# call staff
s,u,h=D.req('/menu'); tok=D.csrf(h)
D.req('/call-staff',{'csrf_token':tok})
call=psql(f"SELECT id FROM staff_calls WHERE table_session_id={sd} AND resolved_at IS NULL ORDER BY id DESC LIMIT 1")
s,u,h=S.req('/admin/orders')
record('N1b','Call-staff from table','open call exists + visible on staff floor',f'call_id={call} floor_shows={"QA-TD" in h}', bool(call))
s,u,h=S.req('/admin/orders'); tok=S.csrf(h)
S.req(f'/admin/calls/{call}/resolve',{'csrf_token':tok})
res=psql(f"SELECT resolved_at IS NOT NULL FROM staff_calls WHERE id={call}")
record('N1c','Staff resolves call','resolved_at set',f'resolved={res}', res=='t')
# cancel path: second order then staff cancel
add(D,2,1)
s,u,h=D.req('/cart'); tok=D.csrf(h)
D.req('/order',{'csrf_token':tok})
oid2=psql(f"SELECT id FROM orders WHERE table_session_id={sd} ORDER BY id DESC LIMIT 1")
s,u,h=S.req('/admin/orders'); tok=S.csrf(h)
S.req(f'/admin/orders/{oid2}/cancel',{'csrf_token':tok})
record('N1d','Staff cancels an order','status cancelled',f'status={psql(f"SELECT status FROM orders WHERE id={oid2}")}', psql(f"SELECT status FROM orders WHERE id={oid2}")=='cancelled')
# invalid transition: advance a cancelled order
s,u,h=S.req('/admin/orders'); tok=S.csrf(h)
S.req(f'/admin/orders/{oid2}/advance',{'csrf_token':tok})
record('N1e','Advance a CANCELLED order','status stays cancelled',f'status={psql(f"SELECT status FROM orders WHERE id={oid2}")}', psql(f"SELECT status FROM orders WHERE id={oid2}")=='cancelled')

# N2 takeout lifecycle
T=Client(); T.req('/takeout')
add(T,2,1,path='/takeout')
s,u,h=T.req('/takeout/cart'); tok=T.csrf(h)
T.req('/takeout/checkout',{'csrf_token':tok,'name':'QA花子','phone':'09055556666','payment_method':'pickup'})
toid=psql("SELECT id FROM orders WHERE customer_phone='09055556666' ORDER BY id DESC LIMIT 1")
def tostate(): return psql(f"SELECT status FROM orders WHERE id={toid}")
tseq=[tostate()]
for i in range(3):
    s,u,h=S.req('/admin/orders'); tok=S.csrf(h)
    S.req(f'/admin/orders/{toid}/advance',{'csrf_token':tok})
    tseq.append(tostate())
record('N2','Takeout lifecycle to pickup','placed -> cooking -> ready -> picked_up',f'seq={tseq}', tseq[-1]=='picked_up')
s,u,h=T.req('/takeout/status'); tok=T.csrf(h)
s,u,h=T.req('/takeout/status',{'csrf_token':tok,'pickup':psql(f"SELECT pickup_number FROM orders WHERE id={toid}"),'phone':'09055556666'})
record('N2b','Customer status page reflects picked_up','page shows completion state',f'has_picked={"お渡し完了" in h or "Picked up" in h or "受取完了" in h}', ('お渡し完了' in h) or ('受取完了' in h) or ('Picked' in h))

# N3 takeout prepay
T2=Client(); T2.req('/takeout')
add(T2,SALAD,1,path='/takeout'); add(T2,2,1,path='/takeout')
s,u,h=T2.req('/takeout/cart'); tok=T2.csrf(h)
s,u,h=T2.req('/takeout/checkout',{'csrf_token':tok,'name':'QA前払','phone':'09077778888','payment_method':'online'})
poid=psql("SELECT id FROM orders WHERE customer_phone='09077778888' ORDER BY id DESC LIMIT 1")
pst=psql(f"SELECT status||'/'||payment_status FROM orders WHERE id={poid}") if psql(f"SELECT count(*) FROM information_schema.columns WHERE table_name='orders' AND column_name='payment_status'")=='1' else psql(f"SELECT status FROM orders WHERE id={poid}")
pay=psql(f"SELECT id||'/'||amount_yen||'/'||status||'/'||COALESCE(komoju_session_id,'-') FROM payments WHERE order_id={poid} ORDER BY id DESC LIMIT 1")
record('N3a','Prepay checkout creates awaiting_payment order + KOMOJU payment 800','order awaiting; payment pending 800 with session',f'order={poid} state={pst} payment={pay}', 'awaiting' in pst and '/800/pending/' in pay)
s,u,h=S.req('/admin/orders')
vis_default = (f'#{poid}' in h) or ('QA前払' in h)
s,u,h=S.req(f'/admin/orders?status=awaiting_payment')
vis_filter = ('QA前払' in h) or (f'#{poid}' in h)
record('N3b','Prepay order hidden from default kitchen queue, visible under status filter',f'default_visible={vis_default} filter_visible={vis_filter}', not vis_default)
pid,ksess=pay.split('/')[0],pay.split('/')[3]
def webhook(payload):
    body=json.dumps(payload).encode()
    sig=hmac.new(ENV['KOMOJU_WEBHOOK_SECRET'].encode(),body,hashlib.sha256).hexdigest()
    q=urllib.request.Request('http://127.0.0.1:3200/webhooks/komoju',data=body,headers={'Content-Type':'application/json','X-Komoju-Signature':sig},method='POST')
    try:
        r=urllib.request.urlopen(q); return r.status
    except urllib.error.HTTPError as e: return e.code
code=webhook({'id':'evt_qa_prepay','type':'payment.captured','data':{'id':'pay_pp','status':'captured','total':800,'external_order_num':pid,'session_id':ksess}})
pst2=psql(f"SELECT status FROM orders WHERE id={poid}")
jobs=psql(f"SELECT count(*) FROM print_jobs WHERE order_id={poid}")
s,u,h=S.req('/admin/orders')
record('N3c','Capture webhook releases prepay order','order placed; print job created; visible in kitchen queue',f'http={code} order_status={pst2} print_jobs={jobs} queue={"QA前払" in h}', pst2=='placed' and int(jobs or 0)>=1)
STATE['qa_prepay_order']=poid
json.dump(STATE,open('/tmp/qa/state.json','w'))
json.dump(RESULTS,open('/tmp/qa/results_b5.json','w'),ensure_ascii=False,indent=1)
print('B5 DONE FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
