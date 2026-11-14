import json, re, sys
sys.path.insert(0,'/tmp/qa')
from harness import Client, staff_login, psql, record, RESULTS
S=staff_login()
# create QA staff
s,u,h=S.req('/admin/staff'); tok=S.csrf(h)
s,u,h=S.req('/admin/staff',{'csrf_token':tok,'display_name':'QA Staff','email':'qa-staff@example.com','password':'QAPassword123!'})
qid=psql("SELECT id FROM staff WHERE email='qa-staff@example.com'")
record('N0','Admin registers QA staff account','account created',f'id={qid} status={s}', bool(qid))
Q=Client()
s,u,h=Q.req('/admin'); tok=Q.csrf(h)
s,u,h=Q.req('/admin',{'csrf_token':tok,'email':'qa-staff@example.com','password':'QAPassword123!'})
record('N0b','QA staff can log in','dashboard reached',f'dashboard={"Dashboard" in h}', 'Dashboard' in h)
# admin deactivates
s,u,h=S.req(f'/admin/staff/{qid}/edit'); tok=S.csrf(h)
s,u,h=S.req(f'/admin/staff/{qid}',{'csrf_token':tok,'display_name':'QA Staff','email':'qa-staff@example.com','password':'','is_active':''})
act=psql(f"SELECT is_active FROM staff WHERE id={qid}")
record('S12a','Admin deactivates QA staff','is_active=false',f'active={act}', act=='f')
s,u,h=Q.req('/admin/orders')
record('S12b','Deactivated staff EXISTING session next request','bounced to login (per-request is_active re-check)',f'login_form={"Log in" in h} orders_data={"Orders" in h and "Log in" not in h}', 'Log in' in h)
Q2=Client()
s,u,h=Q2.req('/admin'); tok=Q2.csrf(h)
s,u,h=Q2.req('/admin',{'csrf_token':tok,'email':'qa-staff@example.com','password':'QAPassword123!'})
record('S12c','Deactivated staff fresh login','refused (no dashboard)',f'dashboard={"Dashboard" in h and "Log in" not in h}', 'Dashboard' not in h or 'Log in' in h)
# reactivate for throttle test
s,u,h=S.req(f'/admin/staff/{qid}/edit'); tok=S.csrf(h)
S.req(f'/admin/staff/{qid}',{'csrf_token':tok,'display_name':'QA Staff','email':'qa-staff@example.com','password':'','is_active':'true'})
act=psql(f"SELECT is_active FROM staff WHERE id={qid}")
# throttle: 5 wrong-password attempts then correct one
T=Client()
msgs=[]
for i in range(5):
    s,u,h=T.req('/admin'); tok=T.csrf(h)
    s,u,h=T.req('/admin',{'csrf_token':tok,'email':'qa-staff@example.com','password':'WrongPass123!'})
    msgs.append('throttled' if 'throttl' in h.lower() or 'too many' in h.lower() or 'ロック' in h or 'しばらく' in h else 'plain-fail')
s,u,h=T.req('/admin'); tok=T.csrf(h)
s,u,h=T.req('/admin',{'csrf_token':tok,'email':'qa-staff@example.com','password':'QAPassword123!'})
locked=('Dashboard' not in h)
throt_msg=('throttl' in h.lower() or 'too many' in h.lower() or 'ロック' in h or 'しばらく' in h or '後ほど' in h or 'minutes' in h.lower())
record('S14','5 failed logins then CORRECT password (pair throttle)','correct login refused while locked + throttle message',f'per-attempt={msgs} correct_after_lock_dashboard={not locked} throttle_msg={throt_msg}', locked and throt_msg)
json.dump(RESULTS,open('/tmp/qa/results_b4d.json','w'),ensure_ascii=False,indent=1)
print('B4D DONE FAILs:',[r['id'] for r in RESULTS if r['result']=='FAIL'])
