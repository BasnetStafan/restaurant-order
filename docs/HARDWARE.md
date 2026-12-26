# Hardware - what the restaurant needs

Researched 2026-11-14 against live Japan retailer and
manufacturer pages. Nothing bought yet at research time;
the purchase was decided 2026-11-20 (Star units — see the
next section). Prices are tax-included
street prices and move around a lot for POS gear - the same
Epson printer was seen at 47,500 / 49,800 / 58,910 / 114,340 yen
on the same day. Re-check on the day of ordering, and buy
printers from a POS specialist shop (Rakuten: Pasokon POS
Center / FK System class), not a big-box store.

## DECIDED 2026-11-20: Star mC-Print3 MCP31LB x2 + CloudPRNT — supersedes the Epson decision and the 2026-11-15 revised plan

Basnet's decisions (2026-11-20): buy TWO Star mC-Print3
MCP31LB units — one kitchen, one counter — and print
DIRECT from the VPS via CloudPRNT. The all-Epson list
below is superseded as the purchase plan; it stays
documented as the supported alternative (ESC/POS
remains in the code as the default format).

Purchase list:
- 2x Star mC-Print3 MCP31LB (kitchen + counter).
  Ethernet + DK cash-drawer port; StarPRNT only (no
  ESC/POS mode). Prices checked 2026-11-20: used
  working units 22,000-33,000 yen each on Mercari
  (2-unit sets seen at 51,000-55,000); new street
  47,850-61,160. Two used + the drawer below is
  approx. 60,000-69,000 yen total; two new would run
  approx. 104,720-131,340 and exceed the old Epson
  list.
- CMI CB-72IV-3/6 cash drawer — 9,020 (spec in the
  2026-11-15 section below), kicked from the COUNTER
  unit's DK port. The drawer is a DC24V 6-pin device,
  the mC-Print3 DK port's class; test the kick on
  arrival — worst case is a pin-swap cable.

Software: the StarPRNT renderer was added 2026-11-20
(app/src/starprnt.rs, shared ticket layout in
escpos.rs). At deploy, BOTH stations' format is set
to "starprnt"; dev keeps the escpos defaults.

Printer setup page (added 2026-11-21): the deploy-day
printer setup is done on the admin Printer Setup page
(/admin/printers, behind the `settings` staff
permission), NOT by editing config.toml: per station
the channel, TCP host/port, CloudPRNT MAC and format,
plus the CloudPRNT user name and credential
(write-only, never shown back). Values saved there
are stored in the printer_settings table and take
effect on the next job or poll — no restart. The
config file remains the fallback for anything never
saved on the page (and the only source on a fresh
install). The page also displays the exact CloudPRNT
server URL to paste into each printer's web page.

Print path: CloudPRNT, no in-store print bridge. Each
printer polls the VPS over HTTPS and receives jobs as
the StarPRNT streams the renderer produces
(application/vnd.star.starprnt); routing is per
printer by MAC address, with one-time setup on each
printer's own web page. The CloudPRNT endpoint set was
BUILT 2026-11-20 (dev-side: controllers/cloudprnt.rs
+ services/cloudprnt_service.rs, the contract in
docs/CLOUDPRNT.md, proven by scripts/cloudprnt_sim.py
at 29/29 and workbook P-16..P-23). Still open at
deploy: the public HTTPS URL on the VPS, entering
that URL + the credentials on each unit's own web
page (the server side of the credential setup is
the Printer Setup page above), a possible firmware
check on used units, and the real-unit print proof.
Database backup (RP-13): before go-live — and before
any database-touching maintenance — run
scripts/backup_db.sh; it writes a restore-proven
pg_dump to ~/backups/restaurant-order/ (outside the
repo). How often it runs and how long dumps are kept
is the operator's policy, not the script's. The printers reach the internet by wired
LAN to the shop router (the MCP31LB has no built-in
Wi-Fi). Raw port-forwarding of TCP 9100 was ruled
out: it would expose an unauthenticated print port
to the internet. Consequences for the older plan:
the shop laptop is no longer a printing standby, and
the optional Raspberry Pi bridge and tablet-as-bridge
items are dropped — a counter screen, if wanted, is
just any browser opened on the billing pages.

Operational note (2026-11-22, review programme Batch 3b):
on CloudPRNT the cash-drawer kick is not a separate
command — it rides the counter receipt's byte stream, so
the drawer opens only when the counter printer next
polls, fetches and prints that receipt. If the printer is
busy, offline or between polls, the drawer can pop
minutes after the cash was taken. Cash-handling procedure
follows from that: take and hold the customer's cash at
the counter until the receipt prints and the drawer
opens; never promise the drawer at a fixed moment, and if
it has not opened, check the printer (paper, network,
poll status) before reaching for the manual key.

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

(Superseded 2026-11-20 — Basnet chose Star and the
second renderer has been built; this section stands
as the record of the earlier reasoning and as the
documentation for the Epson alternative.)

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


## Revised plan (Basnet, 2026-11-15) — supersedes the tiers above; printer and print-path parts superseded 2026-11-20 (see the Star/CloudPRNT decision above)

Basnet's constraints: the shop already has Wi-Fi (no access-point purchase), no kitchen buzzer, and hosting moves to a VPS. Printing split unchanged: order tickets print in the kitchen, the receipt after checkout prints at the counter, and the cash drawer is kicked by the counter printer.

Consequence of the VPS move: the app can no longer push print jobs directly to printer IPs (a cloud server cannot reach inside the shop LAN). An in-store print bridge is required — a small always-on box on the shop LAN that takes jobs from the VPS and forwards the same ESC/POS bytes to the printers on TCP 9100. Recommended: a Raspberry Pi-class box running a polling print agent (jobs queue safely on the VPS while the shop internet is down and print on reconnect). Alternatives: a budget N100 mini-PC as the bridge, or Epson Server Direct Print (no bridge box, but the print layer must be reworked to Epson's polling protocol). Bridge choice is a Session 6 decision. [2026-11-20: the bridge requirement itself was dropped in favour of CloudPRNT — the printers poll the VPS themselves; see the decision section at the top.]

### Revised recommended — approx. 108,620 yen (updated 2026-11-15, cheaper-hardware pass) — printer lines superseded 2026-11-20
- 2x Epson TM-m30III-H (kitchen + counter) — 99,600
- CMI CB-72IV-3/6 cash drawer — 9,020 (the reseller-channel drawer; spec-verified for this setup: DC24V, 6-pin modular connector, maker-stated Epson POS printer support, 3 bill / 6 coin, 330mm wide — same class as the CD-A3336. Test the kick on arrival; worst case is a pin-swap cable. The all-Epson CD-A3336 at 16,371 / 15,660 bizconcie remains the single-vendor alternative.)
- Print bridge — runs on the shop's existing laptop (0 yen). Optional dedicated Raspberry Pi-class box approx. 13,000 (reliability upgrade, not required)

### Revised minimum — same as recommended
The cheaper-hardware pass collapsed the two tiers: the drawer swap was the only saving that survives the requirements, so minimum = recommended = approx. 108,620 yen. The old 111,000 tier (generic 11,300 drawer) is superseded.

### Cheaper-hardware pass (2026-11-15, at Basnet's direction)
Checked whether the reseller-class cheaper units can serve this configuration. Drawer: YES — swapped (above). Printers: NO cheaper swap exists. (1) The commercial bundle's own cheap printers (SII RP-F10 46,310 / MP-B20 26,800, Star mC-Print3) connect by Bluetooth/Lightning to their app — no network interface the bridge can reach — and Star additionally speaks StarPRNT, not ESC/POS. (2) Epson's budget TM-T20III (USB/LAN) costs MORE in Japan's warranted channel (57,860-62,499 yen at POS specialists) than the TM-m30III-H's 49,800 street price; the TM-m30II-H is likewise pricier and discontinued. Grey imports are cheaper overseas but carry no Japan warranty — rejected for a shop's only printers. Conclusion: at 49,800 the TM-m30III-H already IS the cheap network ESC/POS printer in this market; the saving was in the drawer.

### Dropped from the original list
- Yamaha WLX212 access point (shop has Wi-Fi) — was 25,320
- OT-BZ20 buzzer (not wanted) — was 11,330
- In-store server mini-PC (the VPS replaces it) — was 44,500
- APC BR550S-JP UPS (server no longer in-store) — was 25,340
- Lenovo staff tablet (staff screens run in any browser; optional) — was 34,980

### Optional / reliability upgrades
- Buffalo 8-port switch — 6,150 (wire the printers instead of Wi-Fi; fixed IPs or DHCP reservations either way)
- Small UPS for bridge + router — keeps printing alive through a short power cut (printers themselves stay off it)

Also excluded 2026-11-15 at Basnet's direction: QR stands (already owned — the shop prints the QR codes and uses its existing stands) and thermal paper (already stocked).

Plus the VPS itself (monthly rental, not hardware). All printer/drawer/paper prices are the 2026-11-14 verified figures and get re-checked on the day of ordering.

Amendment (Basnet, 2026-11-15): billing is done in the tablet browser against the VPS app (as the staff screens already work). The tablet itself cannot forward print instructions — browsers cannot open raw printer connections, and an HTTPS page cannot call the printers' LAN endpoints — and printing must not depend on the tablet anyway (kitchen tickets print the moment an order lands, tablet or not). The print agent therefore runs on the shop's existing laptop: no Raspberry Pi purchase is required. The Pi remains an optional reliability upgrade (dedicated, always on, nobody closes its lid). Revised totals above reflect printers + drawer only.

Bridge-capable tablets (checked 2026-11-15): a Windows tablet is the first-class single-device option — full Windows runs the print agent in the background while its browser runs billing (Surface Go 4, N200/8GB/64GB, Windows 11 Pro, from 95,700 yen new on Kakaku.com; used Fujitsu ARROWS Tab Q series is the cheap route, battery wear the known risk). An ANDROID tablet can also act as the bridge — Android permits a persistent foreground service with raw network access — but it needs our agent app installed and battery-optimisation whitelisting, so it is the configure-carefully tier (tablets from roughly 15,000-35,000 yen). An iPad CANNOT be the bridge: iOS suspends background apps within minutes, so it is a billing screen only. Any bridge tablet lives plugged in at the counter with sleep disabled. Worth buying only if the shop's laptop should not be tied to the counter — the laptop already does this job for 0 yen.

Target shape (Basnet, 2026-11-15): ONE counter device that is both the cashier (billing screens in its browser — already how the staff app works) and the print bridge. The cash drawer needs no connection to it: the counter printer kicks the drawer when a cash receipt prints, driven by the agent's job bytes. Windows tablet = the clean version (same Rust agent as elsewhere; Surface Go 4 from 95,700 yen new, used ARROWS Tab Q far cheaper). Android tablet = possible but adds a separate Kotlin agent app to build and maintain, plus battery-whitelisting care. iPad = cashier only, never the bridge. Single-device caveat: if it dies mid-service the cashier screen falls back to any phone instantly, but printing has no fallback — keep the agent installed on the shop laptop as a standby (costs nothing). Totals with a new Surface Go 4: approx. 212,000 yen (printers 99,600 + Epson drawer 16,371 + tablet 95,700); the laptop route stays approx. 116,000 yen.

Commercial POS bundle comparison (checked 2026-11-15 against a vendor's official device pages): their headline bundle (iPad 74,800 / stationary printer 46,310 / drawer 9,020 / total approx. 130,680 yen) does not drop into this configuration, for connection reasons rather than price. The 46,310-yen stationary printer is a Seiko Instruments RP-F10 whose vendor connection is Bluetooth or Lightning cable to the iPad app; the 26,800-yen mobile (SII MP-B20) is Bluetooth-only with no auto-cutter and a battery — neither is a network printer a print bridge can reach, and a battery mobile unit is the wrong tool for a kitchen station regardless. Their prices also buy ONE register station; this system needs two stations (kitchen + counter). The 9,020-yen drawer class IS adoptable (a drawer is a 24V solenoid box; match the printer's kick connector). The iPad works for that vendor because its native app talks to the printer; a browser-based system on a VPS cannot use that path. Apples-to-apples, this system on the shop laptop (bridge 0 yen) with the cheaper drawer class totals approx. 109,000 yen — below the commercial bundle, with no subscription.


## FINAL revised hardware list (Basnet, 2026-11-15) — supersedes every tier above

Bluetooth is ruled out as a printer transport (Basnet's decision): printers connect by wired LAN (preferred) or Wi-Fi only. Prices re-check on order day, per the standing note at the top of this file.

### To buy — total 108,620 yen
| Item | Qty | Price (JPY) | Role / connection |
|---|---|---|---|
| Epson TM-m30III-H | 2 | 49,800 each = 99,600 | Kitchen order tickets + counter receipts. 80mm, auto-cutter, native ESC/POS over TCP 9100, via wired LAN (preferred) or Wi-Fi |
| CMI CB-72IV-3/6 cash drawer | 1 | 9,020 | Counter cash drawer, kicked by the counter printer (DC24V, 6-pin modular, Epson-compatible) |

### Already in the shop — 0 yen
- Existing laptop: print bridge (polling agent) + cashier screen (staff billing in its browser). Stays as the printing standby even if a tablet is bought later.
- Existing Wi-Fi: customer phones + staff screens (printers wired where possible).
- QR table stands: already owned (shop prints the QR codes).
- Thermal paper: already stocked.

### Optional — not in the total
- Windows tablet as the single counter device (cashier + bridge): Surface Go 4 from 95,700 new, used Fujitsu ARROWS Tab Q cheaper. Only if the laptop should not live at the counter.
- Dedicated Raspberry Pi-class bridge box: approx. 13,000 (reliability upgrade).
- Buffalo LSW6-GT-8NS 8-port switch: 6,150 (if wiring both printers and the laptop).
- Small UPS for bridge + router: keeps printing alive through a short power cut (printers stay off it).

### Recurring
- VPS rental (monthly): hosts the app; the in-store bridge polls it for print jobs.

### Decided against
- Bluetooth printer connections of any kind (transport ruled out 2026-11-15), including the reseller-channel Bluetooth printers (SII RP-F10 / MP-B20, Star mC-Print3).
- Yamaha WLX212 access point (shop Wi-Fi exists), OT-BZ20 buzzer (not wanted), in-store server mini-PC and large UPS (the VPS replaces them), staff tablet as a requirement (any browser works).
- Counter order entry: ordering stays phone-only (Basnet, 2026-11-15); the counter settles, it does not take orders.

## Reverse proxy and tunnel: which client address the app believes (2026-12-25)

The staff IP allowlist and the login, takeout-lookup and printer throttles key on the client address. The app believes a forwarded address only when told to:

- **Cloudflare tunnel** (cloudflared on the same host): set `TRUST_CF_CONNECTING_IP=1` and `trusted_proxy_ips = ["127.0.0.1"]`. Cloudflare's edge sets `CF-Connecting-IP`; a visitor cannot forge it through the tunnel.
- **nginx, Caddy or another proxy on the same host**: leave `TRUST_CF_CONNECTING_IP` off. A loopback peer is not trusted on its own, because such a proxy passes the client's own `CF-Connecting-IP` through. If the proxy must forward the address, set `TRUST_PROXY_HEADERS=1` and have the proxy overwrite `X-Forwarded-For` (never append a client-sent value), with `trusted_proxy_hops` matching the number of proxies.
- **Shop LAN, no proxy**: change nothing. Each device is judged by its own address.
