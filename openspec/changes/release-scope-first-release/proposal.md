## Why

The owner fixed the scope of the first release (2026-12-26):
- Takeout ships switched off, because its legal items (REL-16 privacy notice, REL-17 Specified Commercial Transactions Act page) are not cleared.
- Qualified-invoice details must come from admin settings and print on the formal receipt and the refund slip.
- Square waits for a sandbox account.

## What Changes

- A per-branch **takeout switch** in shop settings, off by default (branch 1 off). With it off:
  - guest takeout pages show a "not available" page;
  - takeout links hide;
  - staff counter-entry takeout mode, the receipts page and the service pickup table are gated.
  - No takeout code or data is removed.
- An **issuer name** field in shop settings.
- A malformed registration number **warns instead of blocking**.
- The **refund slip** prints the shop block (issuer, address, phone, registration number when set). The formal receipt adds the issuer line.
- **Square stays dormant.** Its bill routes answer 404 while no credentials are configured, and no Square UI shows.
- One migration: `shop_profile.takeout_enabled`, `shop_profile.invoice_issuer_name`.

## Impact

- **Guest:** `/takeout…`; the homepage, C-04c and C-07 links.
- **Staff:** counter entry, the service board, shop settings, the bill page's Square routes.
- **Printing:** escpos/starprnt formal receipt and refund slip.
- **Suites:** the shared setup switches takeout on for throwaway branches. New takeout-off, invoice and Square-off checks.
- **Docs:** the release audit (REL-16/17 parked, Square deferred), spec, page docs, `WORKBOOK_RELEASE_SCOPE.md`.
