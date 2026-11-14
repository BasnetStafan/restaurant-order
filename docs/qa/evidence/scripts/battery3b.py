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
def webhook(payload):
    body=json.dumps(payload).encode()
    sig=hmac.new(ENV['KOMOJU_WEBHOOK_SECRET'].encode(),body,hashlib.sha256).hexdigest()
    q=urllib.request.Request('http://127.0.0.1:3200/webhooks/komoju',data=body,headers={'Content-Type':'application/json','X-Komoju-Signature':sig},method='POST')
    try:
        r=urllib.request.urlopen(q); return r.status
    except urllib.error.HTTPError as e: return e.code

E=cust(TOK['QA-TE']); se=sess_id('QA-TE')
add(E,1,2,{'opt_1':'2','opt_2':'5'})
add(E,SALAD,1)
add(E,2,3)
s,u,h=E.req('/cart'); tok=E.csrf(h)
s,u,h=E.req('/order',{'csrf_token':tok})
tot=psql(f"SELECT sum(total_yen) FROM orders WHERE table_session_id={se} AND id>28")
lines=psql(f"SELECT string_agg(unit_price_yen||'x'||quantity||'='||line_total_yen||'@'||tax_rate,', ' ORDER BY id) FROM order_items WHERE order_id IN (SELECT id FROM orders WHERE table_session_id={se} AND id>28)")
record('F1','Mixed basket re-run: 2x1050@10 + 1x500@8 + 3x300@10','total 3500, 3 lines exact',f'db_total={tot} lines={lines}', tot=='3500' and '500x1=500@8' in lines)
s,u,h=E.req('/bill')
record('F1b','Bill tax breakdown 10%:3000->272, 8%:500->37 (floor, per class)','272 and 37 and 3,500 on bill page',f'272={"272" in h} 37={"37" in h} total={"3,500" in h}', ('272' in h) and ('37' in h) and ('3,500' in h))
s,u,h=E.req('/bill'); tok=E.csrf(h)
E.req('/bill/request',{'csrf_token':tok})
def billpay(amount):
    s,u,h=E.req('/bill'); tok=E.csrf(h)
    return E.req('/bill/pay',{'csrf_token':tok,'amount_yen':str(amount)})
billpay(1500)
pay=psql(f"SELECT id||'/'||COALESCE(komoju_session_id,'-') FROM payments WHERE table_session_id={se} AND method='komoju' ORDER BY id DESC LIMIT 1")
pid,ksess=pay.split('/')
code=webhook({'id':'evt_qa_b1','type':'payment.captured','data':{'id':'pay_b1','status':'captured','total':1500,'external_order_num':pid,'session_id':ksess}})
cap=psql(f"SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id={se} AND status='captured'")
record('F2a','Split part 1: capture 1500 of 3500','captured sum 1500; session still open for 2000',f'http={code} captured={cap}', cap=='1500')
billpay(2000)
pay2=psql(f"SELECT id||'/'||COALESCE(komoju_session_id,'-') FROM payments WHERE table_session_id={se} AND method='komoju' AND status='pending' ORDER BY id DESC LIMIT 1")
pid2,ksess2=pay2.split('/')
code=webhook({'id':'evt_qa_b2','type':'payment.captured','data':{'id':'pay_b2','status':'captured','total':999,'external_order_num':pid2,'session_id':ksess2}})
pst=psql(f"SELECT status FROM payments WHERE id={pid2}")
cap2=psql(f"SELECT COALESCE(sum(amount_yen),0) FROM payments WHERE table_session_id={se} AND status='captured'")
record('W7','REAL amount-mismatch: capture 999 against payment 2000','payment NOT captured (failed); captured stays 1500',f'http={code} payment_status={pst} captured={cap2}', pst!='captured' and cap2=='1500')
S=staff_login()
s,u,h=S.req(f'/admin/billing/{se}'); tok=S.csrf(h)
s,u,h=S.req(f'/admin/billing/{se}/pay',{'csrf_token':tok,'method':'cash','tendered_yen':'2000'})
cashrow=psql(f"SELECT amount_yen||'/'||tendered_yen||'/'||change_yen||'/'||status FROM payments WHERE table_session_id={se} AND method='cash' ORDER BY id DESC LIMIT 1")
sstat=psql(f"SELECT status FROM table_sessions WHERE id={se}")
record('F2b','Counter cash exact 2000 closes the 3500 bill','amount 2000 change 0 captured; session closed',f'cash={cashrow} session={sstat}', cashrow=='2000/2000/0/captured' and sstat=='closed')
json.dump(RESULTS,open('/tmp/qa/results_b3b.json','w'),ensure_ascii=False,indent=1)
print('B3B DONE FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
