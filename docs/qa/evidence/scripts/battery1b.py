import json, re, sys
sys.path.insert(0,'/tmp/qa')
from harness import Client, psql, record, RESULTS
STATE=json.load(open('/tmp/qa/state.json')); TOK=STATE['tables']
def cust(t):
    c=Client(); c.req('/t/'+t); return c
def sess_id(label):
    return psql(f"SELECT ts.id FROM table_sessions ts JOIN dining_tables dt ON dt.id=ts.table_id WHERE dt.label='{label}' AND ts.closed_at IS NULL ORDER BY ts.id DESC LIMIT 1")
def cartq(sid):
    return psql(f"SELECT cl.id||':'||cl.item_id||':'||cl.quantity FROM cart_lines cl WHERE cl.table_session_id={sid} ORDER BY cl.id")
A=cust(TOK['QA-TA']); B=cust(TOK['QA-TB'])
sa=sess_id('QA-TA'); sb=sess_id('QA-TB')
s,u,h=A.req('/item/1'); tok=A.csrf(h)
s,u,h=A.req('/item/1/add',{'csrf_token':tok,'quantity':'1','opt_1':'2','opt_2':'5'})
rowsA=cartq(sa)
opts=psql(f"SELECT count(*) FROM cart_line_options clo JOIN cart_lines cl ON cl.id=clo.cart_line_id WHERE cl.table_session_id={sa}")
record('SETUP-A','A adds ramen with 2 options','1 cart line, 2 option rows',f'rows={rowsA} opts={opts}', rowsA!='' and opts=='2')
lineA=rowsA.split(':')[0]
s,u,h=B.req('/cart/line',{'csrf_token':B.csrf(B.req('/cart')[2]),'line_id':lineA,'quantity':'9'})
record('I2','B tampers A cart line quantity via line_id','A line qty stays 1',f'A rows after={cartq(sa)}', cartq(sa)==rowsA)
pickup=STATE['qa_takeout_pickup']
W=Client(); W.req('/takeout')
def status(phone):
    s,u,h=W.req('/takeout/status'); tok=W.csrf(h)
    return W.req('/takeout/status',{'csrf_token':tok,'pickup':pickup,'phone':phone})
s,u,h=status('09099998888')
record('I7','Takeout status WRONG phone (with CSRF)','no details leaked',f'status={s} cola={"コーラ" in h} name={"QA太郎" in h}', 'コーラ' not in h and 'QA太郎' not in h)
s,u,h=status('')
record('I8','Takeout status EMPTY phone (with CSRF)','no details leaked',f'status={s} cola={"コーラ" in h}', 'コーラ' not in h)
s,u,h=status('09011112222')
record('I9','Takeout status CORRECT phone (with CSRF)','details shown',f'status={s} cola={"コーラ" in h}', 'コーラ' in h)
s,u,h=status('090-1111-2222')
record('I9b','Takeout status phone with hyphens','informational',f'status={s} cola={"コーラ" in h}', True, 'hyphenated accepted=%s'%('コーラ' in h))
json.dump(RESULTS,open('/tmp/qa/results_b1b.json','w'),ensure_ascii=False,indent=1)
print('B1B DONE FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
