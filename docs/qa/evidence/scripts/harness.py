import re, json, urllib.request, urllib.parse, http.cookiejar, urllib.error, subprocess, sys

BASE='http://127.0.0.1:3200'
ENV={}
for line in open('/home/basnet/projects/restaurant-order/.env'):
    line=line.strip()
    if '=' in line and not line.startswith('#'):
        k,v=line.split('=',1); ENV[k]=v.strip().strip('"')

def psql(sql):
    r=subprocess.run(['docker','exec','agentic-db','psql','-U','restaurant','-d','restaurant_order','-t','-A','-F','|','-c',sql],capture_output=True,text=True)
    return r.stdout.strip()

class Client:
    def __init__(self):
        self.cj=http.cookiejar.CookieJar()
        self.op=urllib.request.build_opener(urllib.request.HTTPCookieProcessor(self.cj))
    def req(self,path,data=None,headers=None,method=None):
        url=BASE+path
        body=urllib.parse.urlencode(data).encode() if data is not None else None
        q=urllib.request.Request(url,data=body,method=method or ('POST' if data is not None else 'GET'),headers=headers or {})
        try:
            r=self.op.open(q); return r.status, r.geturl(), r.read().decode('utf-8','replace')
        except urllib.error.HTTPError as e:
            return e.code, url, e.read().decode('utf-8','replace')
    def csrf(self,html):
        m=re.search(r'name="csrf_token" value="([^"]+)"',html)
        return m.group(1) if m else None

def staff_login():
    c=Client(); s,u,h=c.req('/admin')
    tok=c.csrf(h)
    s,u,h=c.req('/admin',{'csrf_token':tok,'email':ENV['STAFF_EMAIL'],'password':ENV['STAFF_PASSWORD']})
    assert 'Dashboard' in h, 'staff login failed'
    return c

RESULTS=[]
def record(tid,name,expected,actual,ok,evidence=''):
    RESULTS.append({'id':tid,'name':name,'expected':expected,'actual':actual,'result':'PASS' if ok else 'FAIL','evidence':evidence[:300]})
    print(json.dumps(RESULTS[-1],ensure_ascii=False),flush=True)

STATE={}
try: STATE=json.load(open('/tmp/qa/state.json'))
except Exception: pass

def setup():
    S=staff_login()
    # QA tables
    for label in ['QA-TA','QA-TB','QA-TD']:
        if label in STATE.get('tables',{}): continue
        s,u,h=S.req('/admin/tables')
        tok=S.csrf(h)
        S.req('/admin/tables',{'csrf_token':tok,'label':label})
        s,u,h=S.req('/admin/tables')
        m=re.search(r'/t/([0-9a-f]{64})',h)
        STATE.setdefault('tables',{})[label]=m.group(1) if m else None
    # QA category
    if 'qa_cat_id' not in STATE:
        s,u,h=S.req('/admin/categories/new')
        tok=S.csrf(h)
        S.req('/admin/categories',{'csrf_token':tok,'name':'QA検証','name_en':'QA Test','display_order':'90'})
        STATE['qa_cat_id']=psql("SELECT id FROM menu_categories WHERE name='QA検証' ORDER BY id DESC LIMIT 1")
    cat=STATE['qa_cat_id']
    # QA items
    def mkitem(key,name,price,tax,soldout=''):
        if key in STATE: return
        s,u,h=S.req('/admin/items/new')
        tok=S.csrf(h)
        data={'csrf_token':tok,'name':name,'name_en':'','category_id':cat,'price_yen':str(price),'tax_rate':str(tax),'printer_target':'kitchen','description':'','description_en':'','display_order':'90','highlight':''}
        if soldout: data['is_sold_out']='true'
        S.req('/admin/items',data)
        STATE[key]=psql(f"SELECT id FROM menu_items WHERE name='{name}' ORDER BY id DESC LIMIT 1")
    mkitem('qa_salad_id','QAサラダ',500,8)
    mkitem('qa_soldout_id','QA売り切れ',400,10)
    # ensure sold-out flag actually set: check DB
    so=psql(f"SELECT is_sold_out FROM menu_items WHERE id={STATE['qa_soldout_id']}")
    if so!='t':
        iid=STATE['qa_soldout_id']
        s,u,h=S.req(f'/admin/items/{iid}/edit')
        tok=S.csrf(h)
        S.req(f'/admin/items/{iid}',{'csrf_token':tok,'name':'QA売り切れ','name_en':'','category_id':cat,'price_yen':'400','tax_rate':'10','printer_target':'kitchen','description':'','description_en':'','display_order':'90','highlight':'','is_sold_out':'true','is_active':'true'})
    json.dump(STATE,open('/tmp/qa/state.json','w'))
    return S

if __name__=='__main__' and len(sys.argv)>1 and sys.argv[1]=='setup':
    S=setup()
    print('SETUP OK', {k:v for k,v in STATE.items() if k!='tables'}, 'tables:', list(STATE.get('tables',{}).keys()))
