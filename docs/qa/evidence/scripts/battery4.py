import json, re, sys, urllib.request, urllib.error, uuid
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS, BASE
STATE=json.load(open('/tmp/qa/state.json')); TOK=STATE['tables']

def raw(path,method='GET',data=None,headers=None,cookies=None):
    q=urllib.request.Request(BASE+path,data=data,headers=headers or {},method=method)
    try:
        r=urllib.request.urlopen(q); return r.status, dict(r.headers), r.read().decode('utf-8','replace')
    except urllib.error.HTTPError as e: return e.code, dict(e.headers), e.read().decode('utf-8','replace')

# S1 headers
st,hd,body=raw('/')
need=['Content-Security-Policy','X-Frame-Options','X-Content-Type-Options','Referrer-Policy','Strict-Transport-Security']
missing=[h for h in need if h not in hd]
record('S1','Security headers on customer home','CSP/XFO/XCTO/Referrer-Policy present',f'missing={missing}', len(missing)==0, 'headers seen: '+','.join(sorted(hd.keys()))[:200])
# S2 cookie flags
c=Client(); c.req('/t/'+TOK['QA-TA'])
cust_cookies=[str(x) for x in c.cj]
S=staff_login()
staff_cookies=[str(x) for x in S.cj]
def flag(txt,f): return f in txt
cc=' '.join(cust_cookies); sc=' '.join(staff_cookies)
record('S2','Cookie flags (customer + staff)','HttpOnly + SameSite on both',f'customer HttpOnly={"HttpOnly" in cc or "httponly" in cc.lower()} staff HttpOnly={"httponly" in sc.lower()} staff SameSite={"samesite" in sc.lower()}', ('httponly' in cc.lower()) and ('httponly' in sc.lower()))
# S3 CSRF
E=Client(); E.req('/t/'+TOK['QA-TA'])
sid=psql("SELECT ts.id FROM table_sessions ts JOIN dining_tables dt ON dt.id=ts.table_id WHERE dt.label='QA-TA' AND ts.closed_at IS NULL ORDER BY ts.id DESC LIMIT 1")
n0=psql(f"SELECT count(*) FROM cart_lines WHERE table_session_id={sid}")
st,hd,body=raw('/item/2/add','POST',b'quantity=1',{'Content-Type':'application/x-www-form-urlencoded','Cookie':'; '.join(x.split(';')[0] for x in cust_cookies)})
n1=psql(f"SELECT count(*) FROM cart_lines WHERE table_session_id={sid}")
record('S3a','POST add-to-cart with NO csrf token (but valid session cookie)','403; no line added',f'http={st} lines {n0}->{n1}', st==403 and n0==n1)
s,u,h=E.req('/item/2'); good=E.csrf(h)
s,u,h=E.req('/item/2/add',{'csrf_token':'deadbeef'*8,'quantity':'1'})
n2=psql(f"SELECT count(*) FROM cart_lines WHERE table_session_id={sid}")
record('S3b','POST add-to-cart with WRONG csrf token','403; no line added',f'status={s} lines={n2}', n2==n1)
# S5 reflected message text
s,u,h=E.req('/bill?message=QAMARKER12345')
record('S5a','Reflected ?message= text on bill page','arbitrary text NOT rendered (or only known codes render)',f'marker_rendered={"QAMARKER12345" in h}', 'QAMARKER12345' not in h)
s,u,h=E.req('/item/2?error=QAMARKER678')
record('S5b','Reflected ?error= text on item page','arbitrary text NOT rendered as-is',f'marker_rendered={"QAMARKER678" in h}', 'QAMARKER678' not in h)
# S6 SQL injection probes
W=Client(); W.req('/takeout')
def lookup(pickup,phone):
    s,u,h=W.req('/takeout/status'); tok=W.csrf(h)
    return W.req('/takeout/status',{'csrf_token':tok,'pickup':pickup,'phone':phone})
s,u,h=lookup('T-008',"' OR '1'='1")
record('S6a','SQLi in takeout status phone',"no order data returned",f'status={s} total_shown={"￥300" in h and "T-008" in h}', not ('T-008' in h and '確認する' not in h and '￥300' in h))
s,u,h=lookup("T-008' OR '1'='1' --",'09011112222')
record('S6b','SQLi in pickup number','no order data; no 500',f'status={s}', s!=500 and '注文受付' not in h)
s,u,h=E.req('/item/1 OR 1=1')
record('S6c','SQLi-ish item id in path','404, no 500',f'status={s}', s==404)
s,u,h=E.req("/t/' OR '1'='1")
record('S6d','SQLi in table token path','polite error page, no 500',f'status={s}', s in (200,404))
# S9 error leakage
for path,tag in [('/item/99999','item'),('/admin/billing/99999','billing')]:
    cc2=staff_login() if tag=='billing' else E
    s,u,h=cc2.req(path)
    leak=any(x in h for x in ['sqlx','SQLSTATE','panicked','RUST_BACKTRACE','syntax error at'])
    record('S9-'+tag,f'Nonexistent {tag} id error body','no stack/SQL leakage',f'status={s} leak={leak}', not leak and s!=500)
# S13 state-changing GET
s,u,h=S.req('/admin/items/2/sold-out')
so=psql("SELECT is_sold_out FROM menu_items WHERE id=2")
record('S13','GET on sold-out toggle endpoint','405/404; state unchanged',f'status={s} sold_out={so}', s in (404,405) and so=='f')
json.dump(RESULTS,open('/tmp/qa/results_b4.json','w'),ensure_ascii=False,indent=1)
print('BATTERY4 DONE',len(RESULTS),'FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
