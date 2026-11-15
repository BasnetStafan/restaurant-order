# Video Storyboard — Restaurant Ordering System Explainer

`restaurant_order_system_explainer.mp4` — 1920×1080, 30 fps, H.264 + AAC.
Total runtime **9 min 41 s**. Every scene is a real recording of the running
system (Playwright-driven Chromium against the live app); no mock-ups, no code,
no terminals. Customer scenes are phone recordings (420×880) composed on a
paper canvas with a short section label; staff scenes are desktop recordings
shown full-frame. Each section opens with a full-size title card (3 s; the
first card runs 3.4 s) carrying a short spoken introduction in the same
voice as the main narration, so the voice-over never falls silent.
Subtitles are burned in (also shipped separately as
`restaurant_order_system_explainer.srt`), and a quiet ambient pad sits
under the narration.

One order is followed end-to-end: dine-in **order #60** — soy sauce ramen
(large portion +¥100, extra hot +¥50) and a cola, **¥1,350**, at the demo table —
plus takeout **order #63**, pickup **T-019**, ¥900.

| # | Time | Title card | What is on screen | Narration beat |
|---|------|-----------|-------------------|----------------|
| 1 | 0:00–0:38 | Your Restaurant, Connected | Phone: the shop home page (Sakura Diner profile), the dine-in menu opening, then the staff orders board | Welcome; one platform, guests order by phone, kitchen sees orders instantly; we follow one real order |
| 2 | 0:38–1:24 | Who Uses the System | Desktop: admin sign-in and dashboard; phone: customer home; desktop: orders board | Three users — guests, staff, owner — each sees only what they need; everything is connected |
| 3 | 1:24–2:24 | Setting Up Your Restaurant | Desktop: sign-in, shop profile form, tables list, notices list, and a new notice typed live (「本日のおすすめ」) | One location; profile appears on every customer page; each table gets a private QR code; notices post announcements |
| 4 | 2:24–3:26 | Building Your Menu | Desktop: categories list, the New Item form filled in live (Gyoza, 6 pieces, ¥600), the options registry, attaching Size + Spiciness to the ramen | Categories; JA/EN names; tax-inclusive prices; option sets registered once and attached; choices travel to the kitchen ticket |
| 5 | 3:26–4:26 | Ordering at the Table | Phone: menu opens from the table code, language switched to English, notice band visible; ramen page — large + extra hot chosen, note "Less salt, please"; cola added; cart reviewed; order placed | Scan → menu, no app/account; options and note; honest tax-inclusive total; order goes straight to the kitchen |
| 6 | 4:26–5:36 | Takeout and Paying the Bill | Phone: takeout menu, order placed for pickup (pay at pickup), pickup number **T-019**, status page lookup; then the table's bill page — totals with per-rate tax, payment choices, "Pay at register" chosen | Takeout with pickup number + status page; bill freezes on request; pay in full, split, or at the register; phone payment happens on the payment partner's secure page — no card is typed on camera |
| 7 | 5:36–6:31 | Inside the Kitchen | Desktop: orders board — order #60 advanced placed → cooking → served; takeout #63 advanced to ready; phone: customer status page shows "Ready for pickup"; desktop: #63 marked picked up | One screen for dine-in + takeout; tickets print automatically; cancellations record a reason; the customer's status page updates |
| 8 | 6:31–7:14 | When Something Runs Out | Desktop: gyoza marked sold out on the items screen; phone: the customer menu shows gyoza greyed, "Sold out", not orderable; desktop: gyoza put back on sale | One-click sold-out switch; guests can see it but cannot order it; one honest line: ingredient-level tracking is a future roadmap item |
| 9 | 7:14–7:59 | Settling Up at the Register | Desktop: billing list, the demo table's bill (¥1,350, incl. tax ¥122 shown), ¥2,000 cash tendered, payment recorded, session closes; phone: the bill page in its register state | Register path completed on camera; change worked out; partial phone payments would show as already paid; session closes when covered |
| 10 | 7:59–8:53 | Running the Day | Desktop: dashboard, staff accounts page, content pages list, dashboard again; phone: the "About Sakura Diner" information page; phone: home page profile block | Dashboard as front desk; per-person staff logins, deactivate on leaving; publish simple information pages; profile is what guests see |
| 11 | 8:53–9:38 | The Whole Journey | Fast recap montage: ramen options page → orders board → billing → takeout pickup number → home page | The whole journey traced once more; thank-you |
| — | 9:38–9:41 | Thank You (outro card) | Title card only, with a spoken closing line | Closing line over the card; music fades out |

## Production notes

- Recordings: `tools/qa/record_a.mjs`, `record_b.mjs`, `record_c.mjs`
  (Playwright, Chromium, real clicks/typing with a visible cursor dot).
- Assembly: per-section speed-fit of real footage to the narration length
  (slow-down ≤ 1.9×, otherwise the last frame is held briefly); no footage was
  staged or composited beyond the phone-on-canvas layout, labels and cards.
- Narration: English TTS, one file per section, aligned per section, plus
  one short spoken introduction per title card in the same voice.
- Music: generated four-note ambient pad (sine tones through a low-pass
  filter), mixed ~20 dB under the voice.
