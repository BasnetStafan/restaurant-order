import json, re, sys
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS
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
S=staff_login()
# N8 register-pay on QA-TB
B=cust(TOK['QA-TB']); sb=sess_id('QA-TB')
add(B,2,1)
s,u,h=B.req('/cart'); tok=B.csrf(h)
B.req('/order',{'csrf_token':tok})
# register tap BEFORE bill request -> must refuse
s,u,h=B.req('/bill'); tok=B.csrf(h)
B.req('/bill/pay-at-register',{'csrf_token':tok})
rp=psql(f"SELECT COALESCE(register_pay_amount_yen,0) FROM table_sessions WHERE id={sb}")
record('N8a','Pay-at-register BEFORE bill request','refused; no register stamp',f'register_amount={rp}', rp=='0')
s,u,h=B.req('/bill'); tok=B.csrf(h)
B.req('/bill/request',{'csrf_token':tok})
s,u,h=B.req('/bill'); tok=B.csrf(h)
B.req('/bill/pay-at-register',{'csrf_token':tok})
row=psql(f"SELECT COALESCE(register_pay_amount_yen,0)||'/'||(register_pay_at IS NOT NULL) FROM table_sessions WHERE id={sb}")
record('N8b','Pay-at-register after bill request (cola 300)','stamp amount=300 + timestamp',f'row={row}', row=='300/t')
ts1=psql(f"SELECT register_pay_at FROM table_sessions WHERE id={sb}")
s,u,h=B.req('/bill'); tok=B.csrf(h)
B.req('/bill/pay-at-register',{'csrf_token':tok})
ts2=psql(f"SELECT register_pay_at FROM table_sessions WHERE id={sb}")
record('N8c','Second register tap is idempotent','timestamp unchanged (first tap wins)',f'{ts1} == {ts2}', ts1==ts2 and ts1!='')
s,u,h=S.req(f'/admin/billing/{sb}')
record('N8d','Staff billing shows Paying at register','badge/text present',f'found={"Paying at register" in h}', 'Paying at register' in h)
s,u,h=S.req(f'/admin/billing/{sb}'); tok=S.csrf(h)
S.req(f'/admin/billing/{sb}/pay',{'csrf_token':tok,'method':'cash','tendered_yen':'300'})
st=psql(f"SELECT status FROM table_sessions WHERE id={sb}")
record('N8e','Staff counter cash closes register-pay session','closed',f'status={st}', st=='closed')
# N9 unlock: QA-TD session, order, freeze, unlock, add works
D=cust(TOK['QA-TD']); sd=sess_id('QA-TD')
add(D,2,1)
s,u,h=D.req('/cart'); tok=D.csrf(h)
D.req('/order',{'csrf_token':tok})
s,u,h=D.req('/bill'); tok=D.csrf(h)
D.req('/bill/request',{'csrf_token':tok})
s,u,h=S.req(f'/admin/billing/{sd}'); tok=S.csrf(h)
S.req(f'/admin/billing/{sd}/unlock',{'csrf_token':tok})
st=psql(f"SELECT status FROM table_sessions WHERE id={sd}")
s,u,h=add(D,2,1)
ln=psql(f"SELECT count(*) FROM cart_lines WHERE table_session_id={sd}")
record('N9','Staff unlock unfreezes the bill','status open; add-to-cart works again',f'session={st} cart_lines={ln}', st=='open' and ln=='1')
# settle TD session quietly at the end? leave open; cleanup phase will note it.
# N10 favourites + reorder on QA-TA
A=cust(TOK['QA-TA']); sa=sess_id('QA-TA')
s,u,h=A.req('/menu'); tok=A.csrf(h)
A.req('/favourites/2',{'csrf_token':tok,'back':'/menu'})
fav=psql(f"SELECT count(*) FROM favourites WHERE table_session_id={sa} AND menu_item_id=2") if psql("SELECT count(*) FROM information_schema.tables WHERE table_name='favourites'")=='1' else 'n/a'
s,u,h=A.req('/menu')
record('N10a','Favourite toggle persists','favourite row + menu reflects',f'fav_rows={fav}', fav=='1')
s,u,h=A.req('/orders')
m=re.search(r'/orders/(\d+)/reorder',h)
if m:
    oid=m.group(1)
    tok=A.csrf(h)
    A.req(f'/orders/{oid}/reorder',{'csrf_token':tok})
    ln=psql(f"SELECT count(*) FROM cart_lines WHERE table_session_id={sa}")
    record('N10b','Reorder own past order','cart gains the lines',f'order={oid} cart_lines={ln}', int(ln or 0)>=1)
else:
    record('N10b','Reorder own past order','reorder control present on history page','no reorder link found', False)
# N5 registry guards
s,u,h=S.req('/admin/options/1'); tok=S.csrf(h)
r=S.req('/admin/options/1/delete',{'csrf_token':tok})
g1=psql("SELECT count(*) FROM option_groups WHERE id=1")
record('N5a','Delete option group ATTACHED to an item','refused; group survives',f'group_rows={g1}', g1=='1')
# value in live cart: attach group2 to salad, add salad w/ value5 on TD cart, try delete value5
s,u,h=S.req(f'/admin/items/{SALAD}/options'); tok=S.csrf(h)
S.req(f'/admin/items/{SALAD}/options/attach',{'csrf_token':tok,'group_id':'2'})
s,u,h=add(D,SALAD,1,{'opt_2':'5'})
lnid=psql(f"SELECT cl.id FROM cart_lines cl WHERE cl.table_session_id={sd} AND cl.item_id={SALAD} ORDER BY cl.id DESC LIMIT 1")
if lnid:
    s,u,h=S.req('/admin/options/2'); tok=S.csrf(h)
    S.req('/admin/options/2/values/5/delete',{'csrf_token':tok})
    v5=psql("SELECT count(*) FROM option_values WHERE id=5")
    record('N5b','Delete option value referenced by a LIVE cart','refused; value survives',f'value_rows={v5}', v5=='1')
else:
    record('N5b','Delete option value referenced by a LIVE cart','setup: salad line with spiciness in cart','no line created',False)
# N7 EN surface
s,u,h=A.req('/menu'); tok=A.csrf(h)
A.req('/lang',{'csrf_token':tok,'lang':'en'})
s,u,h=A.req('/menu')
record('N7','EN menu: EN names where registered, JA fallback otherwise','Soy Sauce Ramen shown; QAサラダ falls back to JA',f'en={"Soy Sauce Ramen" in h} fallback={"QAサラダ" in h}', ('Soy Sauce Ramen' in h) and ('QAサラダ' in h))
s,u,h=A.req('/menu'); tok=A.csrf(h)
A.req('/lang',{'csrf_token':tok,'lang':'ja'})
# N4 CMS unpublish hides XSS notice (also cleanup step 1)
nid=psql("SELECT id FROM notices WHERE title LIKE 'QA<%' ORDER BY id DESC LIMIT 1")
if nid:
    s,u,h=S.req(f'/admin/content/notices/{nid}/edit'); tok=S.csrf(h)
    S.req(f'/admin/content/notices/{nid}',{'csrf_token':tok,'title':'QA notice','body':'qa','title_en':'','body_en':'','display_order':'91','is_published':''})
    s,u,h=A.req('/menu')
    record('N4','Unpublishing a notice hides it from the customer menu','notice text gone',f'present={"QA notice" in h}', 'QA notice' not in h)
json.dump(RESULTS,open('/tmp/qa/results_b5d.json','w'),ensure_ascii=False,indent=1)
print('B5D DONE FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
