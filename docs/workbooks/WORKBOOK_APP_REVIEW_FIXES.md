# Workbook: fixes for the 2026-12-13 whole-app review

| | |
|---|---|
| **Purpose** | Fix the findings of `docs/APP_REVIEW_2026-12-13.md` (H1–H5, M1–M11, L1–L14) |
| **Opened** | 2026-12-13 |
| **Baseline** | HEAD `f936382` (UX Wave 4, committed with the owner's approval 2026-12-13) |
| **Approval** | The owner asked for every finding to be fixed (2026-12-13). Their decisions are in §1 |
| **Money** | Two money rules change, both settled by the owner in §1: **AR-1** (no counter payment after the Z-close) and **AR-2** (option deltas read live in the cart). Every other money item enforces a rule the spec already states (H1: §2.4 per-line cap; H2: W1 branch scoping) |
| **Data** | No migration and no data rewrite. M4 changes runtime-role grants only. Before any database-touching rebuild: a full `pg_dump` proven by a scratch restore |
| **Status** | Built and proven 2026-12-13, uncommitted, awaiting owner review |

## 1. Owner decisions (settled 2026-12-13)

| ID | Finding | Decision |
|---|---|---|
| AR-1 | H3 | After the Z-close of a business day, a **counter payment on a bill left open is refused**, with the same "business day already closed" message as takeout Pay-now and refunds (WQ-3). The close itself becomes atomic |
| AR-2 | M9 | A cart line's **option price delta is read live** from `option_values`, the same way the item price already is |
| AR-3 | M6, M7, L8, L9, L14 | **First slices only.** M7: its user-visible part (the JA-only `request_bill` text and the inline EN/JA literals move into the catalogues; `request_bill` gets a typed refusal). M6: the payment status and payment method enums. L8, L9 and L14 are recorded as the follow-up plan in §5 |
| AR-4 | L1 | `reqwest` is kept until the owner confirms its removal; the other unused crates go |

## 2. Expected results

| Case | Finding | Expected |
|---|---|---|
| AR-H1a | H1 | An item return with aliased keys (`qty_7` + `qty_07`, or `qty_+7`) for the same line merges by line before any check: the merged quantity is checked once against what remains. Over the line → refusal, no `refunds` row |
| AR-H1b | H1 | The returned order-item rows are locked (`FOR UPDATE`, id order) before their refunded totals are read, so two returns of the same line through different payments cannot both pass |
| AR-H1c | H1 | Backstop inside the transaction: the summed `refund_items` amount of every touched line ≤ its `line_total_yen`, or the transaction fails |
| AR-H2a | H2 | A refund whose `payment_id` belongs to a different session or order than the URL's answers 404 and writes nothing (another branch's payment included) |
| AR-H2b | H2 | The audit row of a refund names the session or order that was actually refunded |
| AR-H3a | H3 | Close the day with a bill still open, then try to pay it at the counter: refused with the closed-day message; no `payments` row |
| AR-H3b | H3 | The Z-close runs in one transaction under a per-branch lock (`branches` row `FOR NO KEY UPDATE`, which conflicts with the writes' `FOR SHARE` but not with foreign-key checks): exists-check, summary, closing row and carry-forward float commit together or not at all |
| AR-H3c | H3 | Every business-day money write (counter payment, takeout Pay-now, pickup payment, refund, void, cash in/out, float) takes the branch row `FOR SHARE` and checks the day inside its own transaction through one helper |
| AR-H3d | H3 | A unique-index race on a second close answers the "already closed" message, not a 500 |
| AR-H4 | H4 | `cargo audit` reports 0 vulnerabilities; the `chrono` decision is recorded in `.cargo/audit.toml` |
| AR-H5 | H5 | With proxy headers trusted, the client IP is the right-most `X-Forwarded-For` entry after skipping `trusted_proxy_hops - 1` hops (default 1 hop). A spoofed left-most entry is ignored. The flag is read once into the config. Unit tests cover the spoof |
| AR-M1 | M1 | Reads inside a money transaction run on that transaction's connection (`compute_bill`, `live_rate_groups`, the payment list, the business date) |
| AR-M2 | M2 | Reorder by a session that does not own the order needs the pickup number and the phone, through the lookup throttle. Phone alone → refused |
| AR-M3 | M3 | Money actions (counter payment, zero close, discount, comp, void, return, pickup payment, Z-close, X-check, cash in/out, float) write their audit row inside the action's transaction |
| AR-M4 | M4 | `refunds`, `refund_items`, `register_closings`, `stock_movements`, `cash_movements` are append-only for the runtime role. The REVOKE and GRANT run in one transaction. `cleanup_fixtures.sh` still works |
| AR-M5 | M5 | Every text cell of the audit CSV and the menu CSV exports that starts with `=`, `+`, `-`, `@`, tab or CR is prefixed with `'`. The menu import strips that prefix again, so a round trip is stable |
| AR-M6 | M6 | `PaymentStatus` and `PaymentMethod` enums exist and are used by the payment model and the billing, refund and register services. Behaviour is unchanged |
| AR-M7 | M7 | Request bill refusals come back as a typed refusal. Staff see them from the staff catalogue in the member's language, guests from the customer catalogue. No Japanese literal remains in `billing_service::request_bill`. The guest bill's discount, payment-method and payment-status labels come from the customer catalogue. The carry-forward note is stored language-neutral and rendered from the catalogue |
| AR-M8 | M8 | Single-day report and register figures filter with `created_at >= start AND created_at < end` from one Rust bounds function. Figures are unchanged (reconcile, dashboard and register suites green) |
| AR-M9 | M9 | Changing an option value's price while it is in a cart changes the cart line and the placed order to the new delta (AR-2) |
| AR-M10 | M10 | A CloudPRNT poll with known-good credentials is verified from a short-lived cache (5 min, keyed by a hash of the header and the settings version). Saving printer settings invalidates it |
| AR-M11 | M11 | A handler panic returns the styled 500 page. Requests time out after 30 s (uploads and imports longer) |
| AR-L1 | L1 | `aes-gcm`, `async-trait`, `sha1`, `rmp-serde` removed; stale comments gone; `reqwest` kept (AR-4) |
| AR-L2 | L2 | The `routes.rs` doc comments sit on their own functions |
| AR-L3 | L3 | A DB error in the customer context is logged and shows the server-error page |
| AR-L4 | L4 | Image decoding is limited to 8000×8000 and 256 MiB of allocation |
| AR-L5 | L5 | The uploads directory is configurable (`uploads_dir`); the default keeps today's path, so nothing moves |
| AR-L6 | L6 | Each branch's print queue runs on its own pace (one send in flight per branch, drained back to back, polled every 2 s, 5 s after a failure), so one dead printer never delays another branch's queue, and a busy branch never waits for a slow one. A stop lets in-flight sends finish |
| AR-L7 | L7 | At startup, a WARN is logged for `https://` with `cookie_secure = false`, and for a `0.0.0.0/0` or `::/0` staff allowlist |
| AR-L10 | L10 | A login attempt is reserved under the throttle lock before the Argon2 verify, and released on success |
| AR-L11 | L11 | A permission-check DB error is logged; the staff member sees the generic catalogue error |
| AR-L12 | L12 | The owner pool's connect options turn statement logging off |
| AR-L13 | L13 | A customer GET whose response has no form creates no session row |
| AR-small | — | Unused `_staff_id` removed, stale `refund_service` header fixed, `let _ = order_id;` and `let _ = en;` removed |

## 3. Suite plan

New suite `scripts/test_app_review.sh` (standalone, cookie-jar login once), covering AR-H1a, AR-H2a, AR-H3a, AR-M2, AR-M5 and AR-M9 end to end; unit tests for AR-H5 and the CSV helper. The full regression set runs standalone afterwards, then `cleanup_fixtures.sh` and the showcase check (branch 1: 43 items, 9 categories, 18 tables, shop name TIMuRu). The admin's language ends as `ja`.

## 4. Browser proof

Only AR-M7 changes visible text (the bill page labels and the request-bill refusal). Proof at 390/768/1440 in EN and JA on the guest bill and the staff billing page.

## 5. Follow-up plan (recorded, not built: AR-3)

- **M6 rest:** `SessionStatus` and `OrderStatus` enums with one `is_live()`.
- **M7 rest:** typed refusals for the remaining services, one service per change; `staff_text::current()` leaves `services/`.
- **L8:** a `StaffCtx<P: Permission>` extractor doing gate, branch and text once.
- **L9:** split `counter_entry.rs`, `orders.rs`, `items.rs` and `admin.js` by sub-feature as they are next touched.
- **L14:** render the CSRF token into the base layouts (`<meta name="csrf-token">`, `hx-headers`) and retire the response rewriter.

## 6. Outcome record

Build on `spec-alignment-phase-2` over `f936382`, uncommitted, for owner review.

**Found and fixed during the proof run (2026-12-13):**

- **Stack overflow in the board's pickup payment.** The kitchen suite's
  UW1-47 (cash Picked up, htmx) crashed the debug server: `thread
  'tokio-rt-worker' has overflowed its stack`. `orders.rs` awaits
  `back_with` (all three board renders, inline) from many arms of
  `advance`, and the new Conflict arm plus the in-transaction guard took
  the handler's frame past the 2 MiB worker stack. Fix: `back_with` runs
  its render boxed (`render_back`). Kitchen suite 37/37 after the fix.
- **M9 query named a table that no longer exists** (`item_option_values`;
  the table is `option_values`). Compiles, fails at run time; caught
  before any suite by checking the diff's SQL against the live schema.
  AR-M9 then passed.
- **L6 first cut waited for every branch per pass**, so the fastest queue
  ran at the pace of the slowest printer. Rebuilt as per-branch pacing
  (row AR-L6 above).

**Differences from the expected wording:**

- AR-M8: the bounds are shared SQL builders in `models/jst.rs`
  (`business_day_sql`, `business_days_range_sql`), not a Rust function,
  so each query keeps one statement. Proven equal to the old formula on
  291 orders for cutoffs 00:00, 03:15, 05:00 and 23:30 (0 mismatches).
- AR-M10: the Argon2 success cache is keyed by a SHA-256 of user,
  stored hash and header (5 min), so a changed credential misses it at
  once. The settings are still read fresh on every poll: a first cut
  also kept a 15 s settings snapshot, and the CloudPRNT simulator
  (printer_settings PS-02/PS-04) showed a station switched away from
  CloudPRNT still being served from the stale snapshot. It was removed;
  the settings read is one cheap query, and the Argon2 verify was the cost.
- AR-M3: the counter-entry `order.discount` and `counter_entry.place`
  audits stay after the commit (best effort). They record no money
  movement; moving them is left to the L8/L9 follow-up.
- Online (provider) captures are not refused after a close: the money is
  already taken by the provider.

**Suites (2026-12-13, standalone, on the final binary or re-run after
the last change that touched them):**

| Suite | Result | Suite | Result |
|---|---|---|---|
| app_review (new) | 15 / 15 | reconcile | 24 / 24 |
| dine_in | 83 / 83 | register | 36 / 36 |
| takeout | 42 / 42 | dashboard | 61 / 61 |
| billing | 57 / 57 | rbac | 148 / 148 |
| kitchen | 37 / 37 | tamper | 105 / 105 |
| printing | 33 / 33 | branches | 51 / 51 |
| counter_entry | 31 / 31 | i18n | 24 / 24 |
| printer_settings | 20 / 21 ¹ | reskin | 45 / 45 |
| stock | 29 / 29 | menu | 40 / 40 |
| options | 19 / 19 | cms | 23 / 23 |
| staff | 36 / 36 | locking | 14 / 14 |
| tax | 7 / 7 ² | ux_wave2 | 45 / 45 |
| ux_wave3 | 18 / 18 | ux_wave4 | 36 / 36 |
| ux_wave5 | 44 / 44 | | |

¹ PS-04 (old MAC still answered 200): the known W5-F4 partial-row MAC
inheritance, already awaiting an owner decision. Active `TM Annex`
fixture branches left by the tamper suite have all-empty printer rows,
so they inherit the suite's config MAC. Not caused by this change.
² After the figure-wrap change: `staff_tax_rows_present` reads the page
with the figure spans removed (the text shown is unchanged).

`cleanup_fixtures.sh` ran afterwards (restore-proven backup first; as the
privileged role, so M4's revokes do not affect it). Showcase: branch 1
43 items, 9 categories, 18 tables, shop name TIMuRu; admin language `ja`.
Gate: `scripts/check.sh` ALL CHECKS PASSED (154 + 8 unit tests, audit
0 vulnerabilities, 2 allowed warnings).

