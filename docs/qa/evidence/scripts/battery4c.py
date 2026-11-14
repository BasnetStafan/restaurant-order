import json, re, sys, urllib.request, urllib.error
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS, BASE
STATE=json.load(open('/tmp/qa/state.json')); TOK=STATE['tables']
S=staff_login()
PAY='<script>alert(1)</script>'
ENC='&lt;script&gt;'
def check_xss(tid,where,html):
    raw=PAY in html
    esc=ENC in html
    record(tid,'Stored XSS via '+where,'payload escaped, never raw',f'raw={raw} escaped={esc}', not raw)
# item name XSS
s,u,h=S.req('/admin/items'); tok=S.csrf(h)
s,u,h=S.req('/admin/items',{'csrf_token':tok,'name':'QA'+PAY,'name_en':'','category_id':'1','price_yen':'100','tax_rate':'10','printer_target':'kitchen','description':'x'+PAY,'description_en':'','display_order':'91','highlight':'','is_active':'true'})
xid=psql("SELECT id FROM menu_items WHERE name LIKE 'QA<%' ORDER BY id DESC LIMIT 1")
C=Client(); C.req('/t/'+TOK['QA-TA'])
s,u,h=C.req('/menu'); check_xss('X1','item name on customer menu',h)
s,u,h=C.req(f'/item/{xid}'); check_xss('X2','item name+description on item page',h)
# notice XSS
s,u,h=S.req('/admin/content/notices'); tok=S.csrf(h)
s,u,h=S.req('/admin/content/notices',{'csrf_token':tok,'title':'QA'+PAY,'body':'body'+PAY,'title_en':'','body_en':'','display_order':'91','is_published':'true'})
s,u,h=C.req('/menu'); check_xss('X3','CMS notice on customer menu',h)
s,u,h=C.req('/takeout'); check_xss('X3b','CMS notice on takeout menu',h)
# content page XSS
s,u,h=S.req('/admin/content/pages'); tok=S.csrf(h)
s,u,h=S.req('/admin/content/pages',{'csrf_token':tok,'slug':'qa-xss','title':'QA page','body':'para1'+PAY+'\n\npara2','title_en':'','body_en':'','is_published':'true'})
s,u,h=C.req('/info/qa-xss'); check_xss('X4','CMS content page body on /info',h)
# option group name XSS
s,u,h=S.req('/admin/options'); tok=S.csrf(h)
s,u,h=S.req('/admin/options',{'csrf_token':tok,'name':'QA'+PAY,'name_en':''})
gid=psql("SELECT id FROM option_groups WHERE name LIKE 'QA<%' ORDER BY id DESC LIMIT 1")
if gid:
    s,u,h=S.req(f'/admin/options/{gid}'); tok=S.csrf(h)
    s,u,h=S.req(f'/admin/options/{gid}/values',{'csrf_token':tok,'name':'v1','name_en':'','price_delta_yen':'0','display_order':'1'})
    s,u,h=S.req('/admin/items/1/options'); tok=S.csrf(h)
    s,u,h=S.req('/admin/items/1/options/attach',{'csrf_token':tok,'group_id':gid})
    s,u,h=C.req('/item/1'); check_xss('X5','option group name on item page',h)
# upload abuse (multipart via header csrf)
s,u,h=S.req('/admin/items/3/edit'); tok=S.csrf(h)
def upload(fname,ctype,data):
    boundary='----qaboundary'
    body=b''
    body+=f'--{boundary}\r\nContent-Disposition: form-data; name="image"; filename="{fname}"\r\nContent-Type: {ctype}\r\n\r\n'.encode()+data+f'\r\n--{boundary}--\r\n'.encode()
    q=urllib.request.Request(BASE+'/admin/items/3/image',data=body,method='POST',headers={'Content-Type':f'multipart/form-data; boundary={boundary}','x-csrf-token':tok,'Cookie':'; '.join(c.name+'='+c.value for c in S.cj)})
    try:
        r=urllib.request.urlopen(q); return r.status, r.read().decode('utf-8','replace')
    except urllib.error.HTTPError as e: return e.code, e.read().decode('utf-8','replace')
def imgpath():
    return psql("SELECT COALESCE(image_path,'') FROM menu_items WHERE id=3")
before=imgpath()
st,body=upload('evil.png','image/png',b'this is not an image at all')
record('U1','Upload text file as .png','refused; image unchanged',f'http={st} img {before!r}->{imgpath()!r}', imgpath()==before and st!=500)
st,body=upload('evil.svg','image/svg+xml',b'<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"></svg>')
record('U2','Upload SVG with onload','refused; image unchanged',f'http={st} img->{imgpath()!r}', imgpath()==before)
st,body=upload('fake.png','image/png',b'\x89PNG\r\n\x1a\n'+b'garbage'*50)
record('U3','Upload PNG magic + garbage body','refused (decode fails); image unchanged',f'http={st} img->{imgpath()!r}', imgpath()==before and st!=500)
import base64
png1=base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==')
st,body=upload('ok.png','image/png',png1)
record('U4','Upload valid 1x1 PNG (control)','accepted; image set',f'http={st} img->{imgpath()!r}', imgpath()!='')
s,u,h=S.req('/admin/items/3/edit'); tok=S.csrf(h)
S.req('/admin/items/3/image/remove',{'csrf_token':tok})
record('U4b','Remove uploaded image','image cleared',f'img->{imgpath()!r}', imgpath()=='')
# oversized bodies
q=urllib.request.Request(BASE+'/webhooks/komoju',data=b'x'*300000,method='POST',headers={'Content-Type':'application/json'})
try:
    r=urllib.request.urlopen(q); code=r.status
except urllib.error.HTTPError as e: code=e.code
record('S8a','300KB webhook body (limit 256KB)','413',f'http={code}', code==413)
T=Client(); T.req('/takeout')
s,u,h=T.req('/takeout/cart'); tok=T.csrf(h)
try:
    s,u,h=T.req('/takeout/checkout',{'csrf_token':tok,'name':'x'*100000,'phone':'09011112222','payment_method':'pickup'})
    code=s
except Exception as e: code=str(e)
record('S8b','100KB form field in checkout','413 or clean refusal; no 500',f'result={code}', code!=500)
json.dump(RESULTS,open('/tmp/qa/results_b4c.json','w'),ensure_ascii=False,indent=1)
print('B4C DONE FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
