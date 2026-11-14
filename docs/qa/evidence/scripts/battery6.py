import json, sys, time, subprocess
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS
STATE=json.load(open('/tmp/qa/state.json')); TOK=STATE['tables']
def cust(t):
    c=Client(); c.req('/t/'+t); return c
def sess_id(label):
    return psql(f"SELECT ts.id FROM table_sessions ts JOIN dining_tables dt ON dt.id=ts.table_id WHERE dt.label='{label}' AND ts.closed_at IS NULL ORDER BY ts.id DESC LIMIT 1")
def cap_bytes():
    try: return open('/tmp/qa/print_capture.bin','rb').read()
    except Exception: return b''
def place_order(c):
    s,u,h=c.req('/item/2'); tok=c.csrf(h)
    c.req('/item/2/add',{'csrf_token':tok,'quantity':'1'})
    s,u,h=c.req('/cart'); tok=c.csrf(h)
    c.req('/order',{'csrf_token':tok})
    return psql("SELECT id FROM orders ORDER BY id DESC LIMIT 1")
D=cust(TOK['QA-TD']); sd=sess_id('QA-TD')
before=len(cap_bytes())
oid=place_order(D)
job=psql(f"SELECT id FROM print_jobs WHERE order_id={oid} AND kind='kitchen' ORDER BY id DESC LIMIT 1")
for i in range(8):
    time.sleep(3)
    st=psql(f"SELECT status FROM print_jobs WHERE id={job}")
    if st=='printed': break
data=cap_bytes()[before:]
ok_esc = b'\x1b@' in data and b'\x1dV' in data and len(data)>100
record('PR1','Kitchen ticket prints to fake printer (ESC/POS)','job printed; bytes contain ESC init + cut + content',f'job={job} status={st} new_bytes={len(data)} esc={ok_esc}', st=='printed' and ok_esc)
# printer down
subprocess.run(['pkill','-f','fake_printer.py'])
time.sleep(1)
oid2=place_order(D)
job2=psql(f"SELECT id FROM print_jobs WHERE order_id={oid2} AND kind='kitchen' ORDER BY id DESC LIMIT 1")
time.sleep(22)
row=psql(f"SELECT status||'/'||attempts||'/'||(last_error IS NOT NULL AND last_error<>'') FROM print_jobs WHERE id={job2}")
record('PR2','Printer offline: job retries, not lost','status pending (retrying), attempts>=1, error recorded',f'job={job2} row={row}', row.startswith('pending/') and not row.startswith('pending/0/'))
# printer back
subprocess.Popen(['python3','/tmp/qa/fake_printer.py'],stdout=open('/tmp/qa/printer.log','ab'),stderr=subprocess.STDOUT)
for i in range(12):
    time.sleep(4)
    st=psql(f"SELECT status FROM print_jobs WHERE id={job2}")
    if st=='printed': break
record('PR3','Printer returns: queued job prints on retry','status printed',f'job={job2} status={st}', st=='printed')
# reprint
S=staff_login()
s,u,h=S.req('/admin/orders'); tok=S.csrf(h)
S.req(f'/admin/print-jobs/{job}/reprint',{'csrf_token':tok})
rj=psql(f"SELECT id||'/'||status FROM print_jobs WHERE kind='reprint' AND order_id={oid} ORDER BY id DESC LIMIT 1")
for i in range(8):
    time.sleep(3)
    st=psql(f"SELECT status FROM print_jobs WHERE kind='reprint' AND order_id={oid} ORDER BY id DESC LIMIT 1")
    if st=='printed': break
record('PR4','Staff reprint creates a NEW job that prints','reprint job printed',f'job={rj} final={st}', st=='printed')
json.dump(RESULTS,open('/tmp/qa/results_b6.json','w'),ensure_ascii=False,indent=1)
print('B6 DONE FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
