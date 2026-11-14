import json, re, sys, hmac, hashlib, urllib.request, urllib.error
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS, ENV
STATE=json.load(open('/tmp/qa/state.json')); TOK=STATE['tables']
SALAD=int(STATE['qa_salad_id'])
def cust(t):
    c=Client(); c.req('/t/'+t); return c
def sess_id(label):
    return psql(f"SELECT ts.id FROM table_sessions ts JOIN dining_tables dt ON dt.id=ts.table_id WHERE dt.label='{label}' AND ts.closed_at IS NULL ORDER BY ts.id DESC LIMIT 1")
def add(c,item,qty,opts=None):
    s,u,h=c.req(f'/item/{item}'); tok=c.csrf(h)
    d={'csrf_token':tok,'quantity':str(qty)}; d.update(opts or {})
    return c.req(f'/item/{item}/add',d)
def webhook(payload,secret=None,raw=None,sign=True):
    body=raw if raw is not None else json.dumps(payload).encode()
    headers={'Content-Type':'application/json'}
    if sign:
        sec=(secret if secret is not None else ENV['KOMOJU_WEBHOOK_SECRET']).encode()
        headers['X-Komoju-Signature']=hmac.new(sec,body,hashlib.sha256).hexdigest()
    q=urllib.request.Request('http://127.0.0.1:3200/webhooks/komoju',data=body,headers=headers,method='POST')
    try:
        r=urllib.request.urlopen(q); return r.status
    except urllib.error.HTTPError as e: return e.code

D=cust(TOK['QA-TD']); sd=sess_id('QA-TD')
add(D,1,2,{'opt_1':'2','opt_2':'5'})   # 1050 x2
add(D,SALAD,1)                          # 500 @8%
add(D,2,3)                              # 300 x3
s,u,h=D.req('/cart')
m=re.search(r'(合計|Total)[^0-9]{0,12}([0-9,]+)',h)
cart_total=m.group(2) if m else '?'
s,u,h=D.req('/cart'); tok=D.csrf(h)
s,u,h=D.req('/order',{'csrf_token':tok})
oids=psql(f"SELECT string_agg(id::text,',' ORDER BY id) FROM orders WHERE table_session_id={sd}")
tot=psql(f"SELECT sum(total_yen) FROM orders WHERE table_session_id={sd}")
lines=psql(f"SELECT string_agg(unit_price_yen||'x'||quantity||'='||line_total_yen||'@'||tax_rate,', ' ORDER BY id) FROM order_items WHERE order_id IN (SELECT id FROM orders WHERE table_session_id={sd})")
record('F1','Mixed basket: 2x1050 + 1x500@8% + 3x300 = 3500','total 3500; lines exact',f'cart_page_total={cart_total} orders={oids} db_total={tot} lines={lines}', tot=='3500')
s,u,h=D.req('/bill')
tax_ok=('272' in h) and ('37' in h) and ('3,500' in h or '3500' in h)
record('F1b','Bill page tax breakdown: 10% class 3000 -> 272; 8% class 500 -> 37 (floor)','both figures + total on bill page',f'272={"272" in h} 37={"37" in h} 3500={"3,500" in h}', tax_ok)
# F3 freeze the bill
s,u,h=D.req('/bill'); tok=D.csrf(h)
s,u,h=D.req('/bill/request',{'csrf_token':tok})
st=psql(f"SELECT status FROM table_sessions WHERE id={sd}")
record('F3a','Bill request freezes session','status bill_requested',f'status={st}', st=='bill_requested')
s,u,h=add(D,2,1)
ln=psql(f"SELECT count(*) FROM cart_lines WHERE table_session_id={sd}")
record('F3b','Add-to-cart while bill frozen','refused; no cart line',f'status={s} lines={ln}', ln=='0')
s,u,h=D.req('/cart'); tok=D.csrf(h)
n0=psql(f"SELECT count(*) FROM orders WHERE table_session_id={sd}")
s,u,h=D.req('/order',{'csrf_token':tok})
n1=psql(f"SELECT count(*) FROM orders WHERE table_session_id={sd}")
record('F3c','Place order while bill frozen','refused; order count unchanged',f'{n0}->{n1}', n0==n1)
# F5b register-pay BEFORE bill request must refuse (use TE session later; here D is frozen so:) 
# F4 payment amount tampering on frozen bill (remaining=3500)
def billpay(amount):
    s,u,h=D.req('/bill'); tok=D.csrf(h)
    return D.req('/bill/pay',{'csrf_token':tok,'amount_yen':str(amount)})
np0=psql(f"SELECT count(*) FROM payments WHERE table_session_id={sd}")
s,u,h=billpay(0)
np1=psql(f"SELECT count(*) FROM payments WHERE table_session_id={sd}")
record('F4a','Bill pay amount=0','refused; no payment row',f'status={s} payments {np0}->{np1}', np0==np1)
s,u,h=billpay(-100)
np2=psql(f"SELECT count(*) FROM payments WHERE table_session_id={sd}")
record('F4b','Bill pay amount=-100','refused; no payment row',f'status={s} payments {np1}->{np2}', np1==np2)
s,u,h=billpay(3501)
over=psql(f"SELECT count(*) FROM payments WHERE table_session_id={sd} AND amount_yen>3500")
np3=psql(f"SELECT count(*) FROM payments WHERE table_session_id={sd}")
record('F4c','Bill pay amount=3501 > remaining 3500','refused; no over-amount payment row',f'status={s} payments {np2}->{np3} over_rows={over}', over=='0')
# legit partial 1500
s,u,h=billpay(1500)
pay=psql(f"SELECT id||'/'||amount_yen||'/'||status||'/'||COALESCE(komoju_session_id,'-') FROM payments WHERE table_session_id={sd} AND method='komoju' ORDER BY id DESC LIMIT 1")
pid,amt,pst,ksess=(pay.split('/')+['','','',''])[:4]
record('F4d','Bill pay 1500 creates KOMOJU payment','row pending 1500 with provider session',pay, pst=='pending' and amt=='1500' and ksess!='-')
# forged webhook
st_code=webhook({'id':'evt_qa_forged','type':'payment.captured','data':{'id':'pay_qa','status':'captured','total':1500,'external_order_num':pid,'session_id':ksess}},secret='wrong-secret')
pst2=psql(f"SELECT status FROM payments WHERE id={pid}")
record('W1','Webhook with WRONG signature','400; payment untouched',f'http={st_code} payment_status={pst2}', st_code==400 and pst2=='pending')
# unsigned
st_code=webhook({'id':'evt_qa_unsigned','type':'payment.captured','data':{'id':'pay_qa','status':'captured','total':1500,'external_order_num':pid,'session_id':ksess}},sign=False)
record('W2','Webhook with NO signature','400',f'http={st_code}', st_code==400)
# valid capture
evt={'id':'evt_qa_cap1','type':'payment.captured','data':{'id':'pay_qa_1','status':'captured','total':1500,'external_order_num':pid,'session_id':ksess}}
st_code=webhook(evt)
pst3=psql(f"SELECT status FROM payments WHERE id={pid}")
cap=psql(f"SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id={sd} AND status='captured'")
record('W3','Valid signed capture webhook (1500)','200; captured; captured sum=1500',f'http={st_code} status={pst3} captured_sum={cap}', st_code==200 and pst3=='captured' and cap=='1500')
# replay same event
st_code=webhook(evt)
cap2=psql(f"SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id={sd} AND status='captured'")
record('W4','Replay identical webhook event','200 ack; no double-apply',f'http={st_code} captured_sum={cap2}', st_code==200 and cap2=='1500')
# same event id, different body amount (ledger should dedupe by id)
evt_mod=dict(evt); evt_mod['data']=dict(evt['data']); evt_mod['data']['total']=9999
st_code=webhook(evt_mod)
cap3=psql(f"SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id={sd} AND status='captured'")
record('W4b','Replayed event id with ALTERED amount','ignored; captured sum unchanged',f'http={st_code} captured_sum={cap3}', cap3=='1500')
# unknown payment, valid signature
st_code=webhook({'id':'evt_qa_unknown','type':'payment.captured','data':{'id':'pay_x','status':'captured','total':100,'external_order_num':'999999','session_id':'sess_x'}})
record('W5','Signed webhook for unknown payment id','200 ack; no state change',f'http={st_code}', st_code==200)
# garbage JSON with valid signature over the garbage
st_code=webhook(None,raw=b'not json at all')
record('W6','Signed non-JSON webhook body','400',f'http={st_code}', st_code==400)
# second payment 2000, then capture with WRONG amount 999
s,u,h=billpay(2000)
pay2=psql(f"SELECT id||'/'||COALESCE(komoju_session_id,'-') FROM payments WHERE table_session_id={sd} AND method='komoju' AND status='pending' ORDER BY id DESC LIMIT 1")
pid2,ksess2=(pay2.split('/')+['',''])[:2]
st_code=webhook({'id':'evt_qa_mismatch','type':'payment.captured','data':{'id':'pay_qa_2','status':'captured','total':999,'external_order_num':pid2,'session_id':ksess2}})
pst4=psql(f"SELECT status FROM payments WHERE id={pid2}")
cap4=psql(f"SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id={sd} AND status='captured'")
record('W7','Capture webhook amount 999 vs payment 2000','refused: payment failed/not captured; captured sum stays 1500',f'http={st_code} payment_status={pst4} captured_sum={cap4}', pst4!='captured' and cap4=='1500')
# staff counter cash for the remaining 2000, tendered 5000 -> change 3000, session closes
S=staff_login()
s,u,h=S.req(f'/admin/billing/{sd}'); tok=S.csrf(h)
s,u,h=S.req(f'/admin/billing/{sd}/pay',{'csrf_token':tok,'method':'cash','tendered_yen':'5000'})
cashrow=psql(f"SELECT amount_yen||'/'||tendered_yen||'/'||change_yen||'/'||status FROM payments WHERE table_session_id={sd} AND method='cash' ORDER BY id DESC LIMIT 1")
sstat=psql(f"SELECT status FROM table_sessions WHERE id={sd}")
rj=psql(f"SELECT count(*) FROM print_jobs WHERE table_session_id={sd} AND kind='receipt'")
record('F4e','Counter cash: tendered 5000 for remaining 2000','payment amount=2000 tendered=5000 change=3000 captured; session closed; receipt job queued',f'cash={cashrow} session={sstat} receipt_jobs={rj}', cashrow=='2000/5000/3000/captured' and sstat=='closed')
STATE['qa_paid_session']=sd
json.dump(STATE,open('/tmp/qa/state.json','w'))
json.dump(RESULTS,open('/tmp/qa/results_b3.json','w'),ensure_ascii=False,indent=1)
print('BATTERY3 DONE',len(RESULTS),'FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
