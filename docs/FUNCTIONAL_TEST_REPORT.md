# Functional Test Report — Restaurant Order

- **Date:** 2026-11-14 (JST). Environment and safety baseline as in the
  security report (dev app, port 3200, KOMOJU test mode).
- **Raw tally (batteries b5c + b5d + b5e, printing b6, verify_all):** 32
  recorded checks, 28 pass / 4 fail raw — all four fails were harness
  contract errors (missing hidden `to` field, checkbox semantics) corrected
  in follow-ups; final state is **all workflows passing**, including a full
  dine-in order placed after the last fix (order 57, ¥1,800, advanced
  placed → cooking from the staff UI in a real browser).

## Workflows verified end-to-end

- **Dine-in:** table token → menu → options → cart → order → staff advance
  (placed → cooking → served; there is no `ready` state for dine-in by
  design) → bill request (freeze) → each payment path → close. The advance
  requires the exact target state (optimistic guard); advancing a cancelled
  order is refused; cancel-with-reason works.
- **Call staff:** customer call creates a staff-visible request; resolve works.
- **Takeout, pay-at-pickup:** place → cooking → ready → picked up; status
  page shows the 受取済み label. **Takeout, KOMOJU prepay:** order waits in
  `awaiting_payment` (invisible to the kitchen), the pay page creates the
  KOMOJU session, capture releases it to `placed` and prints.
- **Billing variants:** phone split payments (KOMOJU + cash mix), counter
  cash with change, counter card, pay-at-register intent + close, staff
  unlock of a frozen bill (ordering re-opens).
- **Options master registry:** attach/detach per item; deleting a group that
  is attached is refused; deleting a value referenced by a live cart is
  refused; order snapshots are unaffected by later registry edits.
- **CMS:** notice publish/unpublish reflects on both menus immediately
  (unpublished = hidden); content pages serve at `/info/{slug}` as plain
  text; shop profile edits drive the page chrome with config fallback.
- **Staff registration:** create → login works; deactivation bounces the
  live session on its next request and refuses fresh logins; self-deactivation
  and last-active-staff guards hold; there is no delete (by design).
- **Printing (fake TCP printer on :9100):** kitchen ticket carries ESC/POS
  init + cut; printer offline → job stays pending with attempts + last_error
  recorded (never lost); recovery prints on retry; staff reprint creates a
  new `kind='reprint'` job that prints.
- **Language:** EN menu renders `name_en` with JA fallback; the takeout
  JA/EN toggle works; localised validation messages verified for every new
  QA message constant.
- **Reorder:** a session can reorder its own past order; another session's
  order cannot be reordered (see the security report's IDOR battery: all
  cross-session cart/order/bill/status attempts refused).

## DEFECT F-1 (P1) — "Log out" button dead; in fact every plain admin form was dead in a browser — FIXED, retested

**Symptom (Basnet, live, 2026-11-14 20:57):** clicking **Log out** did
nothing. Reproduced in Chromium from every admin page, on localhost and
through the Cloudflare tunnel: the click fired the submit event, but **no
request was ever sent**.

**Diagnosis trail (two false leads, recorded for honesty):**
1. The template form carries no `csrf_token` field — but this codebase's
   CSRF middleware **injects** the field into every rendered form, and raw
   HTTP logout works (login → POST logout → session invalidated; regression
   check LG passes). Not the cause.
2. A mid-diagnosis battery appeared to show the token missing on
   /admin/orders — an artefact of that script logging its own session out
   before measuring. With fresh sessions the token is present everywhere.

**Root cause:** two multiple-click guards keyed on the same
`form.dataset.submitting` flag. The staff layout loaded the customer
script `app.js` **and** the admin script `admin.js`. On submit, app.js's
guard runs first and sets the flag; admin.js's guard — registered later,
designed in the EC app to be the only guard on admin pages — sees the
flag and calls `preventDefault()` (admin.js:136, captured via a
`preventDefault` stack probe), cancelling **every first submit of every
plain form on the admin surface**. Forms posted over raw HTTP (all the
curl batteries) were unaffected, which is why this only ever showed in a
real browser. Caught by instrumenting Chromium, not by inspection.

**Fix (asset alignment with the EC admin, the governing reference):**
- Staff base layout no longer loads `app.js` (EC admin loads `admin.js`
  only; `app.js` contains zero admin functionality).
- Staff login page now loads `admin.js` instead of `app.js` (EC parity).
- Same change set as the visual P1 (see the visual report): the layout and
  login now load `style.css` → `admin.css` and drop `design.css`, exactly
  EC's order.

**Retests (all passing):**
- Browser, real button click: logout succeeds from /admin and
  /admin/orders, on localhost **and** via the tunnel (POST 303 → login
  form, zero JS errors) — `logout_test.mjs`, 4/4.
- Browser, another plain form: advancing order 57 from the staff orders
  page works (303; DB status placed → cooking).
- HTTP regression: login → POST /admin/logout with the rendered form's
  token → /admin shows the login form (LG).
- The customer surface is untouched by the change (app.js still loads
  there; its guard remains the single guard on that surface).

## Feature removal executed during this programme

**Favourites — REMOVED 2026-11-14 at Basnet's direction** (explicit
approval; his reasoning: no use case in account-less, one-sitting
restaurant ordering). The feature had passed its functional checks earlier
in the programme (session persistence, toggle state). Excision: route +
controller + service + session key deleted; `is_favourite`/`fav_back`
fields removed from all view structs and both controllers; heart-toggle
includes removed from all four customer templates; the toggle partial
deleted; favourite CSS removed from design.css/style.css; UI strings
removed (JA/EN). It was session-only storage — **no database table, no
migration**. Recorded in `docs/BRING_IN_INVENTORY.md` and
`docs/RESTAURANT_FEATURE_MATRIX.md`. Verified after removal: no heart UI
on either menu or item page, `POST /favourites/1` → 404, class audit shows
zero favourite-class residue, full order flow still completes, gate
ALL CHECKS PASSED.

## NOT IMPLEMENTED (never reported as passed)
Branches (roadmap D3), delivery (D2), ingredient/recipe inventory (D1),
coupons/promotions (P1), customer accounts (excluded by design decision
C1), provider refunds, POS cashier sessions. Staff roles/permissions
beyond the single role are roadmap R1–R4.
