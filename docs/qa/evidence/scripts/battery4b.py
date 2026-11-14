import json, re, sys, urllib.request, urllib.error
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS, BASE
STATE=json.load(open('/tmp/qa/state.json')); TOK=STATE['tables']
def raw(path,method='GET',data=None,headers=None):
    q=urllib.request.Request(BASE+path,data=data,headers=headers or {},method=method)
    try:
        r=urllib.request.urlopen(q); return r.status, dict(r.headers), r.read().decode('utf-8','replace')
    except urllib.error.HTTPError as e: return e.code, dict(e.headers), e.read().decode('utf-8','replace')
# S2 proper: raw Set-Cookie on entry + login page flows
st,hd,body=raw('/t/'+TOK['QA-TB'])
sc=hd.get('Set-Cookie','')
record('S2','Cookie flags from raw Set-Cookie (customer session)','HttpOnly + SameSite=Lax present',sc[:160], 'HttpOnly' in sc and 'SameSite=Lax' in sc)
# S10 fixation: staff session id before vs after login
import http.cookiejar
cj=http.cookiejar.CookieJar(); op=urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))
def opreq(path,data=None):
    b=urllib.parse.urlencode(data).encode() if data else None
    q=urllib.request.Request(BASE+path,data=b,method='POST' if data else 'GET')
    try:
        r=op.open(q); return r.read().decode('utf-8','replace')
    except urllib.error.HTTPError as e: return e.read().decode('utf-8','replace')
import urllib.parse
h=opreq('/admin')
def sessval():
    for c in cj:
        if c.name=='staff_session': return c.value
    return None
pre=sessval()
tok=re.search(r'name="csrf_token" value="([^"]+)"',h).group(1)
from harness import ENV
h=opreq('/admin',{'csrf_token':tok,'email':ENV['STAFF_EMAIL'],'password':ENV['STAFF_PASSWORD']})
post=sessval()
record('S10','Staff session id rotation on login','session id CHANGES after login',f'pre={str(pre)[:8]} post={str(post)[:8]} changed={pre!=post and post is not None}', pre!=post)
# S6c/S6d encoded
E=Client(); E.req('/t/'+TOK['QA-TA'])
s,u,h=E.req('/item/1%20OR%201=1')
record('S6c','Encoded SQLi-ish item id','404 no 500',f'status={s}', s==404)
s,u,h=E.req("/t/%27%20OR%20%271%27=%271")
record('S6d','Encoded SQLi in token path','polite error, no 500',f'status={s}', s in (200,404))
# S9 leftovers
S=staff_login()
for path,tag,client in [('/item/99999','item',E),('/admin/billing/99999','billing',S),('/admin/items/99999/edit','item-edit',S),('/info/no-such-page','info',E)]:
    s,u,h=client.req(path)
    leak=any(x in h for x in ['sqlx','SQLSTATE','panicked','RUST_BACKTRACE'])
    record('S9-'+tag,f'Nonexistent {tag}: status + leakage','404-ish, no stack/SQL text',f'status={s} leak={leak}', not leak and s!=500)
# S13
s,u,h=S.req('/admin/items/2/sold-out')
so=psql("SELECT is_sold_out FROM menu_items WHERE id=2")
record('S13','GET sold-out toggle','405/404; unchanged',f'status={s} sold_out={so}', s in (404,405) and so=='f')
# S11 lookup throttle probe: 15 rapid wrong lookups
W=Client(); W.req('/takeout')
codes=[]
for i in range(15):
    s,u,h=W.req('/takeout/status'); tok=W.csrf(h)
    s,u,h=W.req('/takeout/status',{'csrf_token':tok,'pickup':'T-9%02d'%i,'phone':'09000000000'})
    codes.append(s)
record('S11','15 rapid failed takeout-status lookups','throttled/blocked at some point (429/403/message)',f'codes={codes}', any(c in (429,403) for c in codes) or 'ブロック' in h or 'しばらく' in h)
json.dump(RESULTS,open('/tmp/qa/results_b4b.json','w'),ensure_ascii=False,indent=1)
print('B4B DONE FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
