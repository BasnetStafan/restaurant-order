# Workbook — print a table's QR on the shop printer

Owner brief (2026-12-19): table QR links are regenerated, but staff have
no way to print the new QR on paper. This adds a print option, with the
receipt (counter) printer as the default station.

## 1. Constraint: links stay hash-only

The database stores only a hash of each table token (CLAUDE.md:
"Per-table dine-in links are hash-only tokens — never weaken that").
Today the raw link reaches the screen once, through the session's
one-time flash. Printing must not add any durable copy of the link.

- **Not stored in `print_jobs`.** The job row carries kind
  `table_qr`, the station and the branch. It has no link, no token and
  no table label.
- **Held in memory only.** When a QR is created or regenerated (one
  table or all tables), the app keeps the new link(s) in process
  memory for 15 minutes, under a random print ticket. The page carries
  only that ticket.
- **Rendered at serve time** from the held link, like every other
  paper. A reprint, whether single or Reprint all, follows
  `reprint_of` back to the original job's held link.
- **After 15 minutes, or an app restart,** the link is gone. The job
  fails with "QR link no longer held — regenerate the QR to print
  it", and nothing can rebuild the link. This is the price of keeping
  links hash-only, and it is deliberate.
- **Audit rows** carry the count and the station, never a link.

## 2. The paper

Japanese header, printed in the station's command set:

- shop name (centred)
- テーブル {label} (large), and the branch name in a multi-branch shop
- the QR code: the printer's native QR command (ESC/POS `GS ( k`,
  model 2, ECC M; StarPRNT `ESC GS y`), encoding the full ordering URL
- the JA and EN scan lines from the QR sheet
- no URL text and no drawer kick

## 3. The option

- **Where:** a "Print on printer" form on the one-time panel of the
  tables list (after create or regenerate), on the single QR sheet,
  and on the all-tables QR sheet (one slip per table).
- **Station:** a select with Receipt printer (counter) selected by
  default, and Kitchen printer. The button disables in flight.
- **Gating:** the `tables` permission, like the screen itself.
  Tickets are branch-bound: a ticket from another branch, an unknown
  ticket or an expired ticket is refused with "QR link no longer
  held".
- **Unconfigured station:** nothing is queued, and the button answers
  "station printer not set up" (print cluster D).

## 4. Expected results (TQ-nn)

| ID | Case | Expected | Outcome |
|---|---|---|---|
| TQ-01 | Regenerate a table, then press Print on printer with the default station | One `table_qr` job, target `counter`; it prints the label, the native QR command carrying that table's new URL, and the scan lines; no drawer kick |  ✓ printing suite (clean run 56/57; the one failure is FR-05, muse) |
| TQ-02 | The same with Kitchen printer chosen | One job, target `kitchen` |  ✓ suite |
| TQ-03 | Inspect the database after TQ-01/02 | No row in `print_jobs` or `staff_audit_logs` contains the token or the URL |  ✓ suite: 0 rows hold the token; audit "1 to counter", "1 to kitchen" |
| TQ-04 | Regenerate all, then print from the all-tables sheet: all at once, or one table at a time | Print all queues one job per table, each slip carrying its own table's URL; each table's "Print <table> only" queues just that table's slip; a position outside the sheet queues nothing | ✓ suite, on a fixture branch (never branch 1): print one → 1 job with only that label; print all → one per table; out-of-range → nothing |
| TQ-05 | Reprint a printed `table_qr` job through `/admin/print-jobs/{id}/reprint` | The copy is kind `table_qr` and prints the same QR |  ✓ suite (reprint_of followed) |
| TQ-06 | Post an unknown ticket | Refused; no job |  ✓ suite |
| TQ-07 | Counter station not set up | No job; the answer says the station printer is not set up |  ✓ suite |
| TQ-08 | A ticket printed after its hold has expired | Refused; no job. A job whose hold expired before it was served fails with the "no longer held" error and is never printed with any other link (unit test) |  ✓ unit (prune at TTL; unknown/other-branch ticket); expiry not waited out in a suite |
| TQ-09 | The panel and both sheets at 390/768/1440, EN and JA | The form shows with Receipt printer selected; the button disables in flight; nothing overflows | ✓ panel, single sheet, and all-tables sheet (Print all + one Print <table> only per table, each at the counter by default) at 390/768/1440 EN/JA. The tables list at 390 scrolls sideways because of the Regenerate-all card (420px), which predates this work |
| TQ-10 | `public_base_url` is `https://`, and staff open the tables page through the tunnel (plain HTTP to the app, no forwarded scheme trusted) or on any other address | The link shown, sheeted and printed is `public_base_url` + `/t/{token}`, never `http://` | ✓ unit; live on a spare instance set up as behind the tunnel (`http://shop.example/t/…` before, `https://shop.example/t/…` after) |
| TQ-11 | `public_base_url` is `http://` (development) | The link follows the browsed address, as before | ✓ unit; printing suite |
| TQ-12 | On the tables list in a browser, press Regenerate on a row, then Print on printer on the panel that appears, without reloading the page | The panel's print form holds its fields and its button; one job is queued and the slip prints the new link | ✓ reproduced in a browser before the fix (the form was empty and Print sent no request); after it, every print at 390/768/1440 in EN and JA queued and printed, and the slip carried the new link; printing suite checks the answer's markup |
| TQ-13 | The slip's heading (owner, 2026-12-31) | Laid out as on the receipt: the emblem at the left with the shop name beside it, the branch under it in a multi-branch shop, then the table label large in the centre. The emblem is half its former size (128 dots, was 256). Same on 80 and 58 mm, ESC/POS and StarPRNT; a name the font cannot draw prints as text under the emblem | ✓ unit; printing suite; rendered at both widths. Real printer: owner's check |

## 5. Outcome record

Built 2026-12-19. Migration 64 (`table_qr` kind; backup
`restaurant_order-20261219-225452-pre-tableqr.sql`, proven by
scratch restore).

- DV-21 (the link is relative): the printed QR encodes
  `public_base_url` + `/t/{token}`, so a phone camera opens it.
  The on-screen sheet still shows the relative link (DV-21
  stays open there).
- (Heading replaced 2026-12-31, TQ-13.) The slip carries the shop emblem above the name (the owner asked for
  the logo alongside the QR; a native QR prints on its own line, so the
  emblem sits above it).
- One table at a time (owner, 2026-12-19): the all-tables sheet
  carries a "Print <table> only" form under each QR, sending the
  table's position on the sheet (`only`); "Print all tables on
  printer" stays at the top.
- Seen on the real Star (CloudPRNT, counter) 2026-12-19: jobs
  16616 and 16617 printed; the owner received the Table-2 slip and
  used it for a dine-in test.
- Previously not yet seen on the real Star: the native QR command (`ESC GS y`) is
  pinned by unit tests only.
