## Decisions

- **Where the switch lives.** `shop_profile.takeout_enabled` (per branch, default false), edited on the shop settings form.
  - The form carries a hidden marker. A post without the marker keeps the stored value, so an absent field never changes data.
  - The change is audited as `shop_profile.takeout` with on/off.
- **Guest gate.** A middleware on the guest takeout routes (all but `/takeout/b/{code}` and `/takeout/lang`) resolves the phone's takeout branch with the same rule as the menu: the code-chosen branch, else the default. When that branch is off it renders the not-available page (200, guest language, top link).
  - The guest chrome carries `takeout_on` (default branch) so the homepage, C-04c and C-07 hide their takeout links.
- **Staff gate.** A middleware on the counter-entry routes detects takeout intent:
  - `mode=takeout` in the query or the urlencoded body;
  - or the takeout-only paths (receipts, hold, draft delete).
  - For a branch that is off it renders the staff not-available page; htmx posts get `HX-Redirect` to it.
  - One layer means no handler can be missed.
  - The counter-entry mode button and the service pickup table hide.
- **Invoice fields.** `invoice_issuer_name`, with absent-keeps semantics like the switch. The registration-number check becomes a warning computed from the stored value on every render, and the value is stored trimmed as typed.
  - `ReceiptShop` gains `issuer_name`.
  - `render_refund_slip` takes `&ReceiptShop` and prints the same block as the formal receipt.
  - Empty fields print nothing.
- **Square.** `square_start`, `square_status` and `square_cancel` answer 404 when `square_configured()` is false. The rest of the Square UI is already gated by configuration or by Square data that cannot exist without it.

## Risks

- A guest bound to another branch by a takeout code sees that branch's switch. The homepage links follow the default branch, the same as the homepage content.
