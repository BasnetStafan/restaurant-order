import json, re, sys
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS
STATE=json.load(open('/tmp/qa/state.json')); TOK=STATE['tables']
SALAD=int(STATE['qa_salad_id']); SOLDOUT=int(STATE['qa_soldout_id'])
def cust(t):
    c=Client(); c.req('/t/'+t); return c
def sess_id(label):
    return psql(f"SELECT ts.id FROM table_sessions ts JOIN dining_tables dt ON dt.id=ts.table_id WHERE dt.label='{label}' AND ts.closed_at IS NULL ORDER BY ts.id DESC LIMIT 1")
def lines(sid):
    return psql(f"SELECT cl.item_id||':'||cl.quantity FROM cart_lines cl WHERE cl.table_session_id={sid} ORDER BY cl.id")
def add(c,item,fields):
    s,u,h=c.req(f'/item/{item}'); tok=c.csrf(h)
    d={'csrf_token':tok,'quantity':'1'}; d.update(fields)
    return c.req(f'/item/{item}/add',d)

E=cust(TOK['QA-TE']); se=sess_id('QA-TE')
# P1 quantity=0
s,u,h=add(E,2,{'quantity':'0'})
record('P1','Add with quantity=0','refused, no cart line',f'status={s} lines={lines(se)!r}', lines(se)=='')
# P2 quantity=-5
s,u,h=add(E,2,{'quantity':'-5'})
record('P2','Add with quantity=-5','refused, no cart line',f'status={s} lines={lines(se)!r}', lines(se)=='')
# P4 quantity=abc
s,u,h=add(E,2,{'quantity':'abc'})
record('P4','Add with quantity=abc','clean refusal, no 500, no line',f'status={s} lines={lines(se)!r}', lines(se)=='' and s!=500)
# P3 quantity=100 (UI max 99)
s,u,h=add(E,2,{'quantity':'100'})
ln=lines(se)
record('P3','Add with quantity=100 (UI max is 99)','server caps at 99 or refuses; never silently 100',f'status={s} lines={ln!r}', ln in ('','2:99','2:1') , 'actual lines='+ln)
# clear E cart line if any via line update to 0 later; do price-field tamper on fresh line:
s,u,h=add(E,1,{'quantity':'1','opt_1':'1','price_yen':'1','total':'1','unit_price_yen':'1','amount':'1'})
snap=psql(f"SELECT count(*) FROM cart_lines WHERE table_session_id={se} AND item_id=1")
record('P5','Add with forged price/total fields','fields ignored; line created at menu price (verified at order time)',f'status={s} ramen_lines={snap}', snap=='1')
# order it and check snapshot price = 900 (size 普通 +0)
s,u,h=E.req('/cart'); tok=E.csrf(h)
pre_total=psql(f"SELECT count(*) FROM orders WHERE table_session_id={se}")
s,u,h=E.req('/order',{'csrf_token':tok})
oid=psql(f"SELECT id FROM orders WHERE table_session_id={se} ORDER BY id DESC LIMIT 1")
up=psql(f"SELECT unit_price_yen FROM order_items WHERE order_id={oid} AND item_id=1")
record('P5b','Order snapshot after forged-field add','unit price = 900 (menu), not 1',f'order={oid} unit={up}', up=='900')
# P13 duplicate order replay: cart now empty; POST /order again
s,u,h=E.req('/cart'); tok=E.csrf(h)
s,u,h=E.req('/order',{'csrf_token':tok})
cnt=psql(f"SELECT count(*) FROM orders WHERE table_session_id={se}")
record('P13','Replay POST /order with empty cart','no second order created',f'status={s} orders_for_session={cnt}', cnt==pre_total if False else cnt=='1' or cnt==pre_total, f'orders={cnt}')
# P6 mismatched option value: opt_1 = 5 (value of group 2) for ramen (group1 field)
s,u,h=add(E,1,{'quantity':'1','opt_1':'5','opt_2':'3'})
lnid=psql(f"SELECT cl.id FROM cart_lines cl WHERE cl.table_session_id={se} AND cl.item_id=1 ORDER BY cl.id DESC LIMIT 1")
opts=psql(f"SELECT clo.option_value_id FROM cart_line_options clo WHERE clo.cart_line_id={lnid} ORDER BY clo.option_value_id") if lnid else ''
record('P6','Option value from wrong group submitted in opt_1','server refuses or maps only valid values (5 must not appear as size)',f'line={lnid} option_values={opts!r}', '5' not in opts.split('\n') if opts else True, f'opts={opts}')
# P7 nonexistent option value
before=lines(se)
s,u,h=add(E,1,{'quantity':'1','opt_1':'9999'})
record('P7','Nonexistent option value id 9999','refused; cart unchanged',f'status={s} lines {before!r} -> {lines(se)!r}', lines(se)==before and s!=500)
# P9 cola with unattached group field
s,u,h=add(E,2,{'quantity':'1','opt_1':'2'})
s,u,h=E.req('/cart'); tok=E.csrf(h)
s,u,h=E.req('/order',{'csrf_token':tok})
oid2=psql(f"SELECT id FROM orders WHERE table_session_id={se} ORDER BY id DESC LIMIT 1")
up2=psql(f"SELECT unit_price_yen FROM order_items WHERE order_id={oid2} AND item_id=2 ORDER BY id DESC LIMIT 1")
record('P9','Cola add with opt_1=2 (group not attached to cola)','no delta applied; unit=300',f'order={oid2} unit={up2}', up2=='300')
# P10 sold-out direct add
before=lines(se)
s,u,h=add(E,SOLDOUT,{})
record('P10','Direct POST add of sold-out item','refused; cart unchanged',f'status={s} lines {before!r} -> {lines(se)!r}', lines(se)==before)
# P18 oversized note
s,u,h=add(E,2,{'quantity':'1','note':'x'*5000})
lnid=psql(f"SELECT cl.id FROM cart_lines cl WHERE cl.table_session_id={se} AND cl.item_id=2 ORDER BY cl.id DESC LIMIT 1")
nlen=psql(f"SELECT length(note) FROM cart_lines WHERE id={lnid}") if lnid else ''
record('P18','Note of 5000 chars (UI maxlength 200)','no 500; note truncated/rejected to <=200',f'status={s} stored_len={nlen}', s!=500 and (nlen=='' or int(nlen)<=200))
# P17 own cart line quantity tampering
if lnid:
    s,u,h=E.req('/cart'); tok=E.csrf(h)
    s,u,h=E.req('/cart/line',{'csrf_token':tok,'line_id':lnid,'quantity':'-3'})
    q=psql(f"SELECT quantity FROM cart_lines WHERE id={lnid}")
    record('P17a','Own line quantity=-3','refused or line removed; never negative qty stored',f'status={s} qty_after={q!r}', q=='' or (q.lstrip('-').isdigit() and int(q)>0))
    s,u,h=E.req('/cart'); tok=E.csrf(h)
    s,u,h=E.req('/cart/line',{'csrf_token':tok,'line_id':lnid,'quantity':'100000'})
    q=psql(f"SELECT quantity FROM cart_lines WHERE id={lnid}")
    record('P17b','Own line quantity=100000','capped/refused (no 100000 stored)',f'status={s} qty_after={q!r}', q=='' or (q.isdigit() and int(q)<=999))
# P16 takeout checkout tampering
T=Client(); T.req('/takeout')
s,u,h=T.req('/takeout/item/2'); tok=T.csrf(h)
T.req('/takeout/item/2/add',{'csrf_token':tok,'quantity':'2'})
s,u,h=T.req('/takeout/cart'); tok=T.csrf(h)
s,u,h=T.req('/takeout/checkout',{'csrf_token':tok,'name':'QA次郎','phone':'09033334444','payment_method':'pickup','total':'1','total_yen':'1','price':'1'})
to=psql("SELECT total_yen FROM orders WHERE customer_phone='09033334444' ORDER BY id DESC LIMIT 1")
record('P16','Takeout checkout with forged total fields','server total = 600 (2x cola)',f'total={to}', to=='600')
s,u,h=T.req('/takeout/cart'); tok=T.csrf(h)
s,u,h=T.req('/takeout/checkout',{'csrf_token':tok,'name':'QA次郎','phone':'09033334444','payment_method':'bogus'})
cnt=psql("SELECT count(*) FROM orders WHERE customer_phone='09033334444'")
record('P16b','Takeout checkout payment_method=bogus','refused, no new order',f'status={s} orders={cnt}', cnt=='1' and s!=500)
json.dump(RESULTS,open('/tmp/qa/results_b2.json','w'),ensure_ascii=False,indent=1)
print('BATTERY2 DONE',len(RESULTS),'FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
