# Price Tampering Test Report — Restaurant Order

- **Date:** 2026-11-14 (JST). Environment and safety baseline as in the
  security report (dev app, port 3200, KOMOJU test mode, pre-QA dump proven).
- **Raw tally (battery b2 + b2fix):** 18 recorded checks, 13 pass / 5 fail.
  Two of the five fails were harness errors (missing required option group /
  empty cart) and pass on the corrected re-run (`results_b2fix.json`, 2/2).
  The three real defects are below — all fixed and retested.

## Server-side recomputation — verified (tamper attempts refused)

- **Forged price/total fields ignored:** submitting doctored price and total
  fields with an order yields an order snapshot at the menu price (unit ¥900
  exact), never the submitted figures.
- **Option smuggling refused:** an option value from another group, or a group
  not attached to the item, cannot be smuggled into a cart line — no price
  delta is applied (cola stayed ¥300 with a foreign option field attached).
- **Sold-out manipulation refused:** a direct POST adding a sold-out item is
  refused; the item never enters the cart.
- **Replay/duplicate submission:** re-POSTing the order with an emptied cart
  creates nothing (no duplicate order row).
- **Price change after add:** when staff changed an item's price (¥500 → ¥550)
  after it was carted, the cart display and the order snapshot both settled at
  the **new** price — display and charge can never disagree.
- **Quantity abuse on own lines:** −3 and 100000 are refused/capped by the
  service range check (1–20 per add).
- **Takeout forged totals ignored:** the server recomputes; the placed order
  total was the server's ¥600, not the submitted figure.

## Defects found, fixed, retested

### TAM-1 (P3) — Non-numeric quantity silently became 1 — FIXED, retested (R6)
`quantity=abc` fell through `parse().ok()` to a default of 1 in both add
handlers, so a malformed request silently ordered one item.
**Fix:** a present-but-unparseable quantity now parses to 0 and is refused by
the service's existing range check with the standard quantity message
(`controllers/customer/dine_in.rs`, `takeout.rs`); a genuinely absent field
still defaults to 1. **Retest:** `quantity=abc` returns the range message
(数量は1〜20で指定してください) and adds nothing.

### TAM-2 (P3) — Order note length unenforced server-side — FIXED, retested (R5)
The form's `maxlength=200` was the only limit; a 5,000-character note was
stored in full. **Fix:** `ordering_service::add_to_cart` enforces 200
characters centrally (both surfaces share the service) with a dedicated
message constant (JA + EN mapping). **Retest:** the 5,000-character note is
refused with 備考は200文字以内で入力してください.

### TAM-3 (P3) — Invalid `payment_method` silently coerced to pay-at-pickup — FIXED, retested (R7)
Checkout computed `prepay = (method == "komoju")`, so `payment_method=bogus`
quietly placed a pay-at-pickup order the customer never chose.
**Fix:** strict match in takeout checkout — `pickup` → pay-at-pickup,
`komoju` while prepay is available → prepay, anything else (including
`komoju` while unavailable) is a validation error on the cart page.
**Retest:** bogus method shows お支払い方法を選択してください and the takeout
order count is unchanged.

## Conclusion
No tamper attempt moved a price, a total, or an option delta. The three
defects were input-validation gaps at the edges (quantity, note, payment
method), none of which ever trusted a client-supplied amount.
