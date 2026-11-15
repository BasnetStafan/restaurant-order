# Workbook — dine-in ordering (T1 Stage 2)

Suite: `scripts/test_dine_in.sh`. Design sources:
RESTAURANT_ORDER_SPEC (customer flow steps 1–6; Session 2
verification notes; order status placed → cooking → served;
requesting the bill freezes the session; sold-out items are
greyed and cannot be ordered), the language rule (customer
surface Japanese by default, EN toggle per phone session),
RESTAURANT_AUDIT intended semantics for M10 (freeze covers
reorder too), M12 (one quantity cap everywhere: the
single-add cap is 20), U1 (EN-mode errors render in
English), and audit §9 (placement is one transaction:
snapshots, one print job per distinct printer target, cart
cleared; pickup of the shared table cart by everyone at the
table).

| ID | Scenario | Expected result |
|---|---|---|
| DI-01 | Guest opens the table's QR link (/t/{token}) | Redirected to the menu; the phone session is bound to the table's open session |
| DI-02 | The table's token as stored in the database | Only the SHA-256 hash is stored; the hash equals sha256 of the raw token |
| DI-03 | Menu in the default language | Japanese item names are shown |
| DI-04 | Guest switches the toggle to English, then back to Japanese | English names (name_en) are shown in EN mode; Japanese again after switching back |
| DI-05 | Open an item that has option groups | The groups and values are offered, with price deltas shown |
| DI-06 | Add an item choosing a +¥100 option, quantity 2 | The cart line's unit price is item price + ¥100; the line total is 2 × that unit price |
| DI-07 | Add a second item; read the cart total | The cart total is the sum of the line totals |
| DI-08 | Change a cart line's quantity, then set it to 0 | The total follows the new quantity; at 0 the line is gone |
| DI-09 | Add 21 of one item in a single add | Refused: a single add is capped at 20, and the cart is unchanged |
| DI-10 | Set a cart line's quantity to 25 through the quantity update | Refused or capped at 20 — the same cap as a single add applies (audit M12 intended semantics) |
| DI-11 | Add 15 of an item, then add 15 more of the same item (merge) | The merged line never exceeds the cap of 20 (audit M12 intended semantics) |
| DI-12 | Staff marks an item sold out; guest opens the menu and tries to add it | The item shows as sold out and the add is refused; no cart line is created |
| DI-13 | Guest calls staff from the phone | A staff call is recorded against the table session; staff resolves it and the call is marked resolved |
| DI-14 | Place the order | One order row (placed) whose lines snapshot names, unit prices incl. option deltas, tax rates and printer targets; exactly one print job per distinct printer target among the lines; the cart is empty afterwards |
| DI-15 | Place a second round at the same table | A second order joins the same table session; the phone's order list shows both |
| DI-16 | Staff advances an order placed → cooking → served | Each advance lands exactly one step; the phone's order list shows the new status |
| DI-17 | Staff tries to skip a step (placed → served in one advance) | Refused; the status is unchanged |
| DI-18 | After serving, the guest reorders the same order | Its lines are back in the cart (order-again) |
| DI-19 | Guest requests the bill, then tries to add an item | The add is refused with the frozen message; the cart stays empty |
| DI-20 | Guest requests the bill, then tries to reorder a past order | Refused: the freeze covers reorder too (audit M10 intended semantics); the cart stays empty |
| DI-21 | In EN mode, the guest hits the frozen refusal | The refusal renders in English, not Japanese (audit U1 intended semantics) |
| DI-22 | Staff unlocks the bill | The session is open again and adding works |
| DI-23 | A second phone opens the same table's QR link mid-meal | It joins the same open session and sees the same orders (one shared bill per table) |
| OPEN-1 | The exact English wording of customer error messages | The design fixes the LANGUAGE (English in EN mode), not the sentences; wording is the implementer's, only the language is asserted |
| OPEN-2 | Whether the two-phones-one-session check includes simultaneous cart edits merging | Design says the bill is shared; concurrent-edit semantics are not specified |
