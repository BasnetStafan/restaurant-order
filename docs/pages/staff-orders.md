# Staff pages — Orders, Kitchen, Service (S-05 … S-07)

Part of the [page specification](README.md). Product rules:
spec §6.2, §6.3, §7.3–7.5, §9.

Every status label on these pages uses the **staff set**
(spec §6.2): Placed / Cooking / Ready / Served / Picked up
/ Cancelled / Voided (注文済 / 調理中 / 受取可 / 提供済 /
受取済 / 取消 / 無効).

---

## S-05 Orders board — `/admin/orders`

Template `orders.html` + `parts/orders_board.html`.
Permission: `orders`, `kitchen` or `service`. It refreshes
every 30 s (paused while a field has focus).

**Purpose.** The complete list of today's orders for the
working branch, and the place to fix printing problems and
answer calls.

```
1440
┌────────┬───────────────────────────────────────────────────────────────────┐
│sidebar │ Today's orders                                                    │
│        │ [Status ▾][Kind ▾][Table 🔍▾][ Search no./phone/id ]  [Filter]    │
│        │ All 42 · In flight 9 · Printing 1                ← tab counts     │
│        │ ┌ Printing problems (1) ───────────────────────────────────────┐  │
│        │ │ #311 kitchen  order 1042  8 attempts  "connect refused" [Reprint] [Dismiss…] │
│        │ └──────────────────────────────────────────────────────────────┘  │
│        │ ┌ Staff calls (2) ─────────────────────────────────────────────┐  │
│        │ │ Table 5 · 18:42                               [On my way]    │  │
│        │ └──────────────────────────────────────────────────────────────┘  │
│        │ Time  Order Kind    Place   Status          Total  Payment Print Advance   Cancel │
│        │ 18:40 1042 Dine-in Table 5 Cooking Urgent  ¥3,000  —       ✓    [Served]  [Cancel…]│
│        │ 18:31 T-015 Takeout Sato   Ready  Prep 9m ¥2,500 at pickup ✓   [Picked up…]      │
│        │ …                                               ‹ Prev  1/3  Next ›│
└────────┴───────────────────────────────────────────────────────────────────┘
390: filters stack; each order becomes a card (Time · Order · Place on one
line; status badges; total; action buttons full width).
```

**Content**

| Block | Rule |
|---|---|
| Filters | Status (all / each status) · Kind (all / dine-in / takeout) · Table/session (combobox) · Search `q`: pickup number (partial), phone number (last digits), or exact order id. Pagination keeps the filters |
| Tab counts | All · In flight (placed + cooking + ready) · Printing (orders with an unprinted job), counted over the **whole** filtered set (DV-8) |
| Printing problems | Unresolved failed jobs, today's first, then older (DV-9): job, station, kind, order, attempts, last error, **Reprint**, **Dismiss** |
| In-flight print jobs | Pending or claimed jobs, oldest first (up to 20): paper that has not printed yet |
| Staff calls | Open calls: table, time, **On my way** (resolve) |
| Order rows | Time (JST) · order no. (or pickup no.) · kind · place (table label or customer name) · status badge + Urgent + "Prep {n} min" + "Staff entry" · total · payment (takeout: "At pickup" / paid method) · print state · advance · cancel |

**Actions**

| Action | Permission | Result | Refusal |
|---|---|---|---|
| Advance (next status) | The area that owns the move (spec §6.2) | Status moves; event written | Not the owner's area; illegal move; stale (already moved) |
| Picked up (pay-at-pickup takeout) | service / orders | A sheet asks for the method (cash / card) and, for cash, the amount tendered with the change shown; then the payment is recorded and the order moves to picked up, in one transaction | Tendered less than due |
| Cancel | orders / kitchen / service | Placed or cooking only; reason required ("A cancellation needs a reason."). Stock restored; a キャンセル ticket prints if a ticket had printed | Served or ready: no Cancel button (DV-3, use a comp on S-12); has a payment |
| Mark urgent / Clear urgent | Any board key | Priority toggled; audited | — |
| Reprint | Any board key | A new job stamped 【再印刷】 | — |
| Dismiss print problem 🔵 | Any board key | Reason required; the job leaves the panel; audited (DV-9) | No reason |
| On my way | Any board key | Call resolved | Already resolved |
| Void / refund links | register_admin | Go to the bill (S-12) | — |

**States.** Empty: "No orders match." Error loading: a flash
with a Retry link. The payment-alerts panel is removed
(DV-18).

**Acceptance**

| ID | Check |
|---|---|
| S05-A1 | With 25 orders and 20 per page, All shows 25 (DV-8) |
| S05-A2 | A served order shows no Cancel button; a crafted cancel post → refused (DV-3, SA-3-01) |
| S05-A3 | Pay-at-pickup with cash tendered ¥3,000 on ¥2,500 shows change ¥500 and records one cash payment |
| S05-A4 | A failed job disappears after a successful reprint (SA-9-01) |
| S05-A5 | Search "015" finds T-015; search "5678" finds the order with phone …5678 |
| S05-A6 | All headings, column labels and buttons switch to JA (DV-16) |

**Deviations**

| ID | Today |
|---|---|
| PD-6 | Headings, column labels, buttons and the cash/card sheet are hard-coded English (DV-16) |
| PD-7 | Status badges say Pending / Preparing (DV-7) |

---

## S-06 Kitchen display — `/admin/kitchen`

Template `kitchen.html` + `parts/kds_board.html` +
`parts/kds_card.html`. Permission: `kitchen`. Full screen,
with no sidebar. It refreshes every 10 s.

```
1440 (landscape tablet or wall screen)
┌──────────────────────────────────────────────────────────────────────────┐
│ Kitchen display · Main · Sato                    ← Back to admin  Log out│
├────────────────────────┬────────────────────────┬────────────────────────┤
│ PLACED (3)             │ COOKING (2)            │ READY (1)              │
│ ┌────────────────────┐ │ ┌────────────────────┐ │ ┌────────────────────┐ │
│ │URGENT Table 5  7m  │ │ │Takeout T-015 Sato  │ │ │Takeout T-012       │ │
│ │ 2 Butter chicken   │ │ │ 1 Biryani          │ │ │ Ready for pickup   │ │
│ │   Medium           │ │ │ 12m (red)          │ │ └────────────────────┘ │
│ │   ⚠ no nuts        │ │ │ [Mark ready]       │ │                        │
│ │ [Start cooking]    │ │ │ [Urgent] [Reject…] │ │                        │
│ │ [Urgent] [Reject…] │ │ └────────────────────┘ │                        │
│ └────────────────────┘ │                        │                        │
├────────────────────────┴────────────────────────┴────────────────────────┤
│ Leftovers from earlier days — still open (2)                              │
└──────────────────────────────────────────────────────────────────────────┘
≤ 900px: the three columns stack in one column (Placed, then Cooking, then Ready).
```

**Card content.** Kind badge (Dine-in + table, or Takeout +
pickup no. + name) · Urgent badge · age in minutes (amber
at ≥ 5, red at ≥ 10) · **kitchen-station lines only**:
quantity, name, options, and the note highlighted with ⚠ ·
prep time once cooking.

| Column | Shows | Action |
|---|---|---|
| Placed | Orders `placed` with ≥ 1 kitchen line | **Start cooking** → cooking |
| Cooking (takeout) | | **Mark ready** → ready |
| Cooking (dine-in) | | No button; a "With service" chip (serving belongs to service) |
| Ready | Takeout orders `ready` | No button; a "Ready for pickup" chip |
| Leftovers strip | Open orders from earlier business dates ("Leftovers from earlier days — still open" / 前日以前の未完了分) | The same actions; up to 100 shown, then "+{n} more" |

On every card: **Urgent / Clear urgent** · **Reject…**
(placed and cooking only; reason required; it is a cancel).
Sort: urgent first, then oldest first. Orders whose lines
are all counter-station never appear.

**Acceptance**

| ID | Check |
|---|---|
| S06-A1 | An order with only drinks (counter station) never shows |
| S06-A2 | A card turns amber at 5 min and red at 10 min |
| S06-A3 | Reject without a reason is refused; with a reason, the card leaves and stock is restored |
| S06-A4 | Orders before the business-day start appear in Leftovers, not in the columns |
| S06-A5 | A Kitchen-only account can use the whole page and nothing else |

---

## S-07 Service view — `/admin/service`

Template `service.html` + `parts/service_board.html`.
Permission: `service`. It refreshes every 30 s.

```
390
┌─────────────────────────────┐
│ ☰ Home   Service            │
│ Ready for pickup (1)        │
│ ┌─────────────────────────┐ │
│ │ T-015 · Sato · 4m ready │ │
│ │ ¥2,500 · Pay at pickup  │ │
│ │ (•) Cash  ( ) Card      │ │
│ │ Tendered [ 3,000 ]      │ │
│ │ Change ¥500             │ │
│ │ [     Picked up       ] │ │
│ └─────────────────────────┘ │
│ To serve (2)                │
│ │ Table 5 · URGENT · 11m  │ │
│ │ [     Mark served     ] │ │
│ Just served                 │
│  Table 3 18:20 · prep 14m   │
│ Open calls (1)              │
│  Table 7 · 18:44 [On my way]│
└─────────────────────────────┘
1440: the four sections as two columns (Pickup + To serve | Just served + Calls).
```

| Section | Content | Action |
|---|---|---|
| Ready for pickup | Takeout orders `ready`, urgent first, then oldest: pickup no., name, time since ready, total, payment state | **Picked up**. For pay-at-pickup, the method and tendered fields are inline, with the change computed live |
| To serve | Dine-in orders `cooking`: table, age, urgent | **Mark served** |
| Just served | The latest 10 dine-in orders served today: table, time, prep duration | — |
| Open calls | Unresolved calls: table, time | **On my way** |

Empty sections show "Nothing here right now."

| ID | Check |
|---|---|
| S07-A1 | Picked up for a pay-at-pickup order records the payment and the status in one step; a tendered amount below the total is refused |
| S07-A2 | A Service-only account can serve and hand over, but sees no Start cooking control |
| S07-A3 | Yesterday's calls are gone after rollover (DV-6, SA-6-05) |
