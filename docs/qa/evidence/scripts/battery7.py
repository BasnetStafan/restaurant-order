import json, sys, time, threading, urllib.request
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS
STATE=json.load(open('/tmp/qa/state.json')); TOK=STATE['tables']
SALAD=int(STATE['qa_salad_id'])
def cust(t):
    c=Client(); c.req('/t/'+t); return c
def sess_id(label):
    return psql(f"SELECT ts.id FROM table_sessions ts JOIN dining_tables dt ON dt.id=ts.table_id WHERE dt.label='{label}' AND ts.closed_at IS NULL ORDER BY ts.id DESC LIMIT 1")
# P11 price change after add (TD session; clear its cart first via SQL for isolation)
D=cust(TOK['QA-TD']); sd=sess_id('QA-TD')
psql(f"DELETE FROM cart_lines WHERE table_session_id={sd}")
s,u,h=D.req(f'/item/{SALAD}'); tok=D.csrf(h)
D.req(f'/item/{SALAD}/add',{'csrf_token':tok,'quantity':'1','opt_2':'3'})
s,u,h=D.req('/cart')
import re
shown_550='550' in h; shown_500='￥500' in h or '>500<' in h
S=staff_login()
s,u,h=S.req(f'/admin/items/{SALAD}/edit'); tok=S.csrf(h)
S.req(f'/admin/items/{SALAD}',{'csrf_token':tok,'name':'QAサラダ','name_en':'','category_id':'2','price_yen':'550','tax_rate':'8','printer_target':'kitchen','description':'','description_en':'','display_order':'90','highlight':'','is_active':'true'})
s,u,h=D.req('/cart')
after_550='550' in h
s,u,h=D.req('/cart'); tok=D.csrf(h)
D.req('/order',{'csrf_token':tok})
snap=psql(f"SELECT unit_price_yen FROM order_items WHERE item_id={SALAD} AND order_id=(SELECT id FROM orders WHERE table_session_id={sd} ORDER BY id DESC LIMIT 1) ORDER BY id DESC LIMIT 1")
record('P11','Price change 500->550 AFTER add-to-cart','cart display and order snapshot agree (both old or both new price)',f'cart_before_change_500={shown_500} cart_after_shows_550={after_550} snapshot={snap}', (after_550 and snap=='550') or ((not after_550) and snap=='500'), f'cart_after_550={after_550} snap={snap}')
# restore price
s,u,h=S.req(f'/admin/items/{SALAD}/edit'); tok=S.csrf(h)
S.req(f'/admin/items/{SALAD}',{'csrf_token':tok,'name':'QAサラダ','name_en':'','category_id':'2','price_yen':'500','tax_rate':'8','printer_target':'kitchen','description':'','description_en':'','display_order':'90','highlight':'','is_active':'true'})
# PERF1: seed 120 items in QA category (direct SQL, owner role)
psql("INSERT INTO menu_items (name, price_yen, tax_rate, category_id, printer_target, is_active, display_order, description) SELECT 'QA大量'||g, 100+g, 10, 2, 'kitchen', true, 100+g, '' FROM generate_series(1,120) g")
def timed(url,client=None):
    c=client or Client()
    t0=time.time(); s,u,h=c.req(url); return (time.time()-t0)*1000, s, len(h)
C0=Client(); C0.req('/t/'+TOK['QA-TA'])
times=[timed('/menu',C0)[0] for _ in range(3)]
record('PF1','Menu page with 122 active items (load time)','renders < 1500ms locally',f'times_ms={[round(t) for t in times]}', max(times)<1500)
times_t=[timed('/takeout',Client())[0] for _ in range(3)]
record('PF1b','Takeout menu with 122 items','renders < 1500ms',f'times_ms={[round(t) for t in times_t]}', max(times_t)<1500)
psql("DELETE FROM menu_items WHERE name LIKE 'QA大量%'")
# PERF2: 10 concurrent placements on 10 tables (reuse QA tables + PhoneTest tables tokens only for QA ones; create 6 more QA tables quickly)
toks={}
import re as _re
for i in range(6):
    label=f'QA-P{i}'
    s,u,h=S.req('/admin/tables'); tok=S.csrf(h)
    s,u,h=S.req('/admin/tables',{'csrf_token':tok,'label':label})
    m=_re.search(r'/t/([0-9a-f]{64})',h)
    if m: toks[label]=m.group(1)
alltok={'QA-TA':TOK['QA-TA'],'QA-TB':TOK['QA-TB'],'QA-TD':TOK['QA-TD'],'QA-TE':TOK['QA-TE']}; alltok.update(toks)
def worker(label,token,results):
    try:
        c=cust(token)
        sid=sess_id(label)
        psql(f"DELETE FROM cart_lines WHERE table_session_id={sid}")
        s,u,h=c.req('/item/2'); tok=c.csrf(h)
        c.req('/item/2/add',{'csrf_token':tok,'quantity':'2'})
        s,u,h=c.req('/cart'); tok=c.csrf(h)
        before=psql(f"SELECT count(*) FROM orders WHERE table_session_id={sid}")
        s,u,h=c.req('/order',{'csrf_token':tok})
        row=psql(f"SELECT total_yen FROM orders WHERE table_session_id={sid} ORDER BY id DESC LIMIT 1")
        results[label]=(s,row)
    except Exception as e:
        results[label]=('ERR',str(e)[:60])
res={}
threads=[threading.Thread(target=worker,args=(l,t,res)) for l,t in alltok.items()]
t0=time.time()
for th in threads: th.start()
for th in threads: th.join()
wall=(time.time()-t0)*1000
okc=sum(1 for v in res.values() if v[1]=='600')
record('PF2','10 concurrent order placements (10 tables, 2x cola each)','all succeed; every total exactly 600',f'{res} wall_ms={round(wall)}', okc==len(alltok), str(res)[:250])
# PF3 timings for key pages
S2=staff_login()
for name,url,client in [('admin orders','/admin/orders',S2),('admin billing','/admin/billing',S2),('admin items','/admin/items',S2),('item page','/item/1',C0),('cart','/cart',C0)]:
    ms,s,l=timed(url,client)
    record('PF3-'+name,f'{name} load time','< 1000ms, status 200',f'{round(ms)}ms status={s} bytes={l}', ms<1000 and s==200)
json.dump(RESULTS,open('/tmp/qa/results_b7.json','w'),ensure_ascii=False,indent=1)
print('B7 DONE FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
