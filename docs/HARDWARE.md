# Hardware - what the restaurant needs

Researched 2026-11-14 against live Japan retailer and
manufacturer pages. Nothing bought. Prices are tax-included
street prices and move around a lot for POS gear - the same
Epson printer was seen at 47,500 / 49,800 / 58,910 / 114,340 yen
on the same day. Re-check on the day of ordering, and buy
printers from a POS specialist shop (Rakuten: Pasokon POS
Center / FK System class), not a big-box store.

## DECIDED 2026-11-14: Epson TM-m30III-H

Basnet approved the Epson recommendation. A standing price
watch applies: if a cheaper verified Japan price for the
TM-m30III-H (or the OT-BZ20 / CD-A3336) shows up, flag it
before any purchase - POS street prices move daily.

## Cheaper-price check (2026-11-14, after the decision)

No new-unit list price under the 49,800 yen baseline was
verified. What exists:

- Buzzer OT-BZ20: bizconcie 10,682 yen incl. tax (saves 648).
- Drawer CD-A3336: bizconcie 15,660 yen incl. tax (saves 711).
  Bundle both at bizconcie (both are order-in items; the
  bundle also clears any small-order shipping threshold).
- Printer: Yahoo! Shopping (FK System) 49,800 yen with 6%
  PayPay points back (2,738 pt, needs PayPay-balance payment
  + LINE link) - effectively 47,062 yen. Rakuten (Store Store)
  listed 48,000 yen and an opened-box unit at 46,200-47,500
  yen, but both pages were stale at check time - re-confirm
  price and stock on the day of ordering.
- The previous TM-m30II-H is NOT a saving: new stock costs
  more (~53,900 yen), it is discontinued, slower (250 mm/s),
  and Wi-Fi is an add-on where the III-H has it built in.

## The decision that matters: Epson, not Star

ESC/POS is Epson's own command set. The TM-m30III-H takes raw
ESC/POS over TCP 9100 exactly as the print layer is designed -
no uncertainty. Star printers (TSP100IV, mC-Print3) natively
speak StarPRNT, not ESC/POS; a Feb 2026 Star announcement added
ESC/POS emulation to the TSP100IV in the US, but it could not be
verified for Japanese retail units/firmware, and mC-Print3 has
no ESC/POS mode at all. Buying Star means writing a second
renderer. Recommendation: all-Epson, one model for both roles -
one spare unit, one paper size, one code path.

## Recommended setup - about 297,000 yen

| Item | Price (JPY) | Notes |
|---|---|---|
| Epson TM-m30III-H x2 (kitchen + counter) | 49,800 each | 80mm, 300mm/s, auto-cutter, LAN + Wi-Fi + BT + USB-C, drawer-kick port, IPX2 front (kitchen-rated). Rakuten Pasokon POS Center, incl. 5 rolls |
| Epson OT-BZ20 external buzzer | 11,330 | The m30III-H has no loud built-in kitchen buzzer. Order with the printers - one listing showed a very long lead time |
| Epson CD-A3336 cash drawer | 16,371 | 3 bill / 6 coin, 330mm, printer-driven RJ11 kick from the counter printer |
| Mini-PC, Intel N100, 16GB, fanless | 44,500 | Runs Linux + PostgreSQL + this app 24/7, ~6-15W, no fan to clog. Tsukumo-class Japan channel (HiMeLE Quieter 4C seen at this price; stock churns - any in-stock N100/16GB fanless unit) |
| APC BR550S-JP UPS | 25,340 | 550VA sine-wave. Rides the PC + switch + AP through a short outage, clean DB shutdown. Printers do NOT go on the UPS. Yodobashi |
| Yamaha WLX212 Wi-Fi AP | 25,320 | Business AP, separate customer/staff SSIDs. Needs PoE injector or AC adapter (sold separately). Skip if the shop Wi-Fi already has a good guest SSID |
| Buffalo LSW6-GT-8NS switch | 6,150 | 8-port GbE: router, PC, 2 printers, AP, spare. Yodobashi |
| Lenovo Idea Tab 11" (staff tablet) | 34,980 | Floor/billing screen is just a browser - do not overspend. Lenovo Japan direct |
| Thermal paper 80mm, 50-roll case | 8,690 | High-preservation grade for receipts (tax records), normal for kitchen tickets |
| Acrylic QR table stands x10 | 19,800 | 1,980 each; per-table QR + table number |

## Minimum viable setup - about 111,000 yen

One TM-m30III-H at the counter (kitchen tickets print at the
pass), a generic RJ11 cash drawer (11,300 - must be 24V, some
cheap imports are 12V and will not fire), a GMKtec G3-class
N100 mini-PC (~26,000, street price survey), a Buffalo switch
(6,150), 20 paper rolls (3,289), laminated QR table tents x10
(6,600), existing shop Wi-Fi, staff use the PC screen instead of
a tablet, and a small UPS (~7,980 - this one price, for the APC
BE425M-JP, is from a 2026 guide and was NOT verified on a
retailer page; budget the BR550S-JP if certainty matters).
Total 111,119 yen with the unverified UPS price.

## Installation rules (from the research)

- Printers wired, always: LAN drops to the kitchen and counter,
  fixed IPs / DHCP reservations.
- Customer phones must reach only the server's order pages -
  never the printer IPs or PC admin ports (separate SSIDs /
  VLAN, AP above supports it).
- Drawer-kick port warning: on Epson TM models the external
  buzzer and the drawer share the kick-port arrangement. The
  kitchen unit takes the buzzer (no drawer there); the counter
  unit takes the drawer. Do not plan buzzer + drawer on one
  printer without checking the physical unit.
- LAN cabling/install sundries estimated at ~5,000 yen
  (unverified - depends on kitchen distance).
