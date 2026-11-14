import json, re, sys, hmac, hashlib, urllib.request, urllib.error
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS, ENV
STATE=json.load(open('/tmp/qa/state.json')); TOK=STATE['tables']
poid=int(STATE.get('qa_prepay_order') or 35)
# NOTE: prepay pay-page is gated by the ordering session's stored order id; use a fresh takeout order end-to-end in ONE session
T=Client(); T.req('/takeout')
def add(c,item,qty,path='/takeout'):
    s,u,h=c.req(f'{path}/item/{item}'); tok=c.csrf(h)
    return c.req(f'{path}/item/{item}/add',{'csrf_token':tok,'quantity':str(qty)})
add(T,2,2)
s,u,h=T.req('/takeout/cart'); tok=T.csrf(h)
s,u,h=T.req('/takeout/checkout',{'csrf_token':tok,'name':'QA前払2','phone':'09088889999','payment_method':'komoju'})
poid=psql("SELECT id FROM orders WHERE customer_phone='09088889999' ORDER BY id DESC LIMIT 1")
s,u,h=T.req(f'/takeout/pay/{poid}')
tok=T.csrf(h)
s,u,h=T.req(f'/takeout/pay/{poid}',{'csrf_token':tok})
pay=psql(f"SELECT id||'/'||amount_yen||'/'||status||'/'||COALESCE(komoju_session_id,'-') FROM payments WHERE order_id={poid} ORDER BY id DESC LIMIT 1")
record('N3a2','Pay page POST creates KOMOJU session + payment row','pending 600 with session id',f'order={poid} payment={pay} http={s}', '/600/pending/' in pay)
pid,ksess=pay.split('/')[0],pay.split('/')[3]
def webhook(payload):
    body=json.dumps(payload).encode()
    sig=hmac.new(ENV['KOMOJU_WEBHOOK_SECRET'].encode(),body,hashlib.sha256).hexdigest()
    q=urllib.request.Request('http://127.0.0.1:3200/webhooks/komoju',data=body,headers={'Content-Type':'application/json','X-Komoju-Signature':sig},method='POST')
    try:
        r=urllib.request.urlopen(q); return r.status
    except urllib.error.HTTPError as e: return e.code
code=webhook({'id':'evt_qa_pp3','type':'payment.captured','data':{'id':'pay_pp3','status':'captured','total':600,'external_order_num':pid,'session_id':ksess}})
ost=psql(f"SELECT status FROM orders WHERE id={poid}")
jobs=psql(f"SELECT count(*) FROM print_jobs WHERE order_id={poid}")
S=staff_login()
s,u,h=S.req('/admin/orders')
record('N3c','Prepay capture: order released, printed, listed','placed + >=1 print job + on floor board',f'http={code} status={ost} jobs={jobs} listed={"QA前払2" in h}', ost=='placed' and int(jobs or 0)>=1)
# return-flow recheck: another pending prepay, hit return without capture -> still awaiting
add(T,2,1)
s,u,h=T.req('/takeout/cart'); tok=T.csrf(h)
T.req('/takeout/checkout',{'csrf_token':tok,'name':'QA前払2','phone':'09088889999','payment_method':'komoju'})
poid2=psql("SELECT id FROM orders WHERE customer_phone='09088889999' AND status='awaiting_payment' ORDER BY id DESC LIMIT 1")
s,u,h=T.req(f'/takeout/pay/{poid2}'); tok=T.csrf(h)
T.req(f'/takeout/pay/{poid2}',{'csrf_token':tok})
s,u,h=T.req(f'/takeout/pay/{poid2}/return')
ost2=psql(f"SELECT status FROM orders WHERE id={poid2}")
record('N3d','Return from KOMOJU without capture','order stays awaiting_payment (return page does not trust the redirect)',f'status={ost2}', ost2=='awaiting_payment')
STATE['qa_prepay_pending']=poid2
json.dump(STATE,open('/tmp/qa/state.json','w'))
json.dump(RESULTS,open('/tmp/qa/results_b5c.json','w'),ensure_ascii=False,indent=1)
print('B5C DONE FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
