# Workbook — staff calls on the counter printer

Design approved by the owner 2026-12-28. Spec: §5.2 step 5, §9.

## 1. Problem

Staff miss calls in busy hours: on the Service screen a new call is
highlighted for 10 seconds and chimes once (when sound is on); the
Orders board does neither. The call itself does not clear: it stays
listed until a staff member resolves it or the business date changes.
What passes unnoticed is the alert, so a call also prints on paper.

## 2. Design

**The slip.** Counter station, in Japanese and English, with no drawer
kick. Top to bottom:

| Part | First slip of a call | Follow-up slip |
|---|---|---|
| Heading | スタッフ呼び出し / STAFF CALL | 追加の用件 / CALL UPDATE |
| Table | The table's label at 3x, the largest text | The same |
| Reason | The reason at 2x | The **added** reason at 2x, after a "+" |
| Time | When the guest called | When the reason was added |
| Earlier | none | The reasons already sent, normal size, and the time of the first call |

A label too long for the paper at 3x wraps, never clips. A reason whose
two languages do not fit one 2x line takes two lines. A reprint is
stamped 【再印刷】 REPRINT.

**When it prints.**

| Event | Paper | Why |
|---|---|---|
| New call | One slip | The paper record |
| A **new** reason on an open call | One follow-up slip | Otherwise the paper says "Water" while the table also has a question |
| A reason already on the open call | Nothing | The paper already says it |
| A call after staff resolved the last one | One slip | It is a new call |

**Spam limit.** The four fixed reasons and the no-repeat rule allow at
most **4 slips per open call**, however often the guest taps and however
many phones the table has. Only staff resolving the call (or the day
rollover) starts a new one.

**One transaction.** The call and its print job are saved together
(spec O2), under the table session's row lock: a saved call always has
its job when the counter has a printer, and two phones calling at once
print one first slip. The print itself happens later, in the worker, so
a dead printer never blocks a guest.

**What the job stores.** Kind `staff_call`, target `counter`, the
session, the call, the reasons as they stood at that moment and the time
of the tap. A slip printed late, retried or reprinted therefore says what
it said when it was queued, even if the call has changed since.

**Failure.** The existing job rules: retries with backoff, failed after 8
attempts, then listed under Printing problems on the **Orders board**
with Reprint and Dismiss (the Printers page shows only test prints). A
reprint needs the board's own permission, as a kitchen ticket's does. An
unconfigured counter station queues nothing; the call is still saved.

**Screens.** No change. Calls already stay until staff resolve them,
which is the right rule: a timer would hide a guest nobody has answered.

**Out of scope.** Takeout has no table calls. No money rule is touched.

## 3. Cases

| ID | Case | Expected | Outcome |
|---|---|---|---|
| CS-01 | A guest taps Water; the counter has a printer | One `staff_call` job, target `counter`, linked to the call; it prints the heading, the table label at 3x, お水 / Water at 2x and the time of the call; no drawer kick | PASS (suite; unit pins the bytes) |
| CS-02 | The guest taps Water again while the call is open | No new job; still one open call | PASS (suite, both phones) |
| CS-03 | The guest adds Question | One follow-up slip: 追加の用件 / CALL UPDATE, + 質問 / Question at 2x, お水 / Water under Earlier with the first call's time | PASS (suite) |
| CS-04 | The guest adds the other two reasons, then taps all four again | 4 jobs in total for the call, never more | PASS (suite) |
| CS-05 | Staff resolve the call; the guest taps Water again | A new call and one new first slip | PASS (suite) |
| CS-06 | The printer is down through the last attempt | The job is `failed` and is listed under Printing problems on the Orders board as "Staff call" (JA スタッフ呼び出し) with Reprint | PASS (suite; EN and JA label in the browser at 390/768/1440) |
| CS-07 | Reprint that job with the printer back, after the call has gained a reason | A new `staff_call` job linked to the original prints the original's reasons and time, stamped 【再印刷】 REPRINT; the failed job leaves the list | PASS (suite) |
| CS-08 | The counter station has no printer set up | The call is saved and shown to staff; no job | PASS (suite) |
| CS-09 | Two phones of one table call at the same moment with the same reason | One call, one job | PASS (suite, four taps at once) |
| CS-10 | An unknown reason is posted | 400; no call, no job | PASS (suite) |
| CS-11 | Layout on 80 mm and 58 mm, both command sets; a long table label | The table is the only 3x text; nothing is wider than the paper; no text is lost | PASS (unit) |
| CS-12 | The slip on the real counter printer | As CS-01 and CS-03 | ⏳ needs the real printer |

Run 2026-12-28 on private copies of the database (backup
`restaurant_order-20261228-220441-pre-mig75.sql`, proven by restore).
On the Orders board a failed call slip shows "-" in the Order column, as
every paper without an order does; the table is on the slip and in the
board's list of open calls.
