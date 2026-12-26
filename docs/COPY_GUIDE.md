# TIMuRu — Copy guide (EN / JA)

| | |
|---|---|
| **Purpose** | One voice for every user-facing string, in English and Japanese (UX-X8). New and changed strings follow it; the UX-X1 sweep (Wave 3) applies it to every existing staff string |
| **Status** | 2026-12-12. The glossary (§4) was approved by the owner (UQ3-2, `docs/workbooks/WORKBOOK_UX_WAVE3.md`) |
| **Where strings live** | Staff: `app/src/staff_text.rs`. Guests: the customer text catalogue. Never in a template or a handler (spec L1) |

---

## 1. Who reads what

| Reader | Voice | Example (EN / JA) |
|---|---|---|
| Guest (QR, takeout, shop pages) | Polite and warm. Japanese in です/ます form, with お/ご where natural. Full sentences | "Your order has been sent to the kitchen." / 「ご注文をキッチンに送信しました。」 |
| Staff on a task screen (board, kitchen, register, billing) | Short labels and verbs. No sentence where a word does. Japanese plain noun or verb forms, no です/ます on buttons | "Record payment" / 「支払いを記録」 |
| Staff reading a message (refusal, confirmation, help note) | One plain sentence: what happened, then what to do. Japanese in です/ます form | "Cash needs the amount received. Enter it and try again." / 「現金ではお預かり金額が必要です。入力してからもう一度お試しください。」 |

## 2. Rules for both languages

| # | Rule |
|---|---|
| C1 | Say what happened and what to do next. Never only "Error" or 「エラー」 |
| C2 | No codes, IDs or internal names on screen: not `order.cancel`, not `card_external`, not an HTTP status. An order number or receipt number is fine: staff use it |
| C3 | Money is shown with the full-width yen sign and separators: ￥2,754 (both languages). Tax wording follows spec §8.6 (tax included, its class) |
| C4 | Numbers are digits in both languages: 3件, 12:05, 2点 |
| C5 | A button names its action ("Save", "Reprint all"), not "OK" or "Yes". A destructive confirm names the consequence ("Cancel order #9059? The kitchen ticket is voided.") |
| C6 | English is count-neutral where a count is filled in: "{n} failed", "Changes saved: {n}". No plural forms in the catalogue |
| C7 | A Japanese string is written as Japanese, not translated word for word. Particles and order follow Japanese; a placeholder may move |
| C8 | One term per thing, in every screen (§4). A new term needs a glossary line first |
| C9 | Product and protocol names stay as they are: TIMuRu, CloudPRNT, Star mC-Print, TCP, MAC, QR, CSV, JST (§5) |
| C10 | No comment, file name or string mentions an outside source or product it was modelled on |
| C11 | Shop words are shop data, not catalogue text: the shop name, homepage tagline, hero, story and moving band come from Settings → Shop and Homepage words. The catalogue holds only product copy and neutral defaults (phase 4, 2026-12-26) |

## 3. Japanese specifics

| # | Rule |
|---|---|
| J1 | Buttons and tabs: noun or verb stem, no です/ます: 保存, 再印刷, 会計する |
| J2 | Messages and help notes: です/ます, ending in 。 |
| J3 | Full-width punctuation in Japanese text: 、。「」（）・ |
| J4 | Katakana long vowel marks are kept: カテゴリー, プリンター, ユーザー |
| J5 | Guest pages use honorifics (ご注文, お会計, お呼び出し); staff pages do not (注文, 会計, 呼び出し) |

## 4. Glossary (approved UQ3-2, 2026-12-12)

Terms in **bold** are proposed changes from what is on
screen today; the others are already used and stay.

| Thing | English | Japanese | Note |
|---|---|---|---|
| Orders board | Orders | 注文ボード | |
| Kitchen display | Kitchen | キッチン | |
| Service view | Service | サービス | |
| Counter order entry | Order entry | 注文入力 | |
| Held receipt | Held receipt | 一時保存伝票 | |
| Billing | Billing | 会計 | |
| Take payment | Take payment | 会計する | |
| Register cash | Register cash | レジ現金 | |
| Opening float | Opening float | **釣銭準備金** | Today mixed English |
| Day closing | Day closing | 点検・精算 | |
| X-check / Z-close | Check / Close | 点検 / 精算 | |
| Tendered | Amount received | お預かり | |
| Change | Change | お釣り | |
| Refund | Refund | 返金 | |
| Cancelled (an order) | Cancelled | **キャンセル済み** | Today 取消 |
| Voided (a payment or bill) | Voided | **取消済み** | Today 無効, which also means Inactive |
| Inactive (an account, table, branch) | Inactive | 無効 | |
| Placed | Placed | 注文済み | **送り仮名 added**: today 注文済 |
| Cooking | Cooking | 調理中 | |
| Ready | Ready | 受取可 | |
| Served | Served | **提供済み** | Today both 提供済 and 提供済み |
| Picked up | Picked up | 受取済み | **送り仮名 added** |
| Category | Category | **カテゴリー** | Today both カテゴリ and カテゴリー |
| Item (on the menu) | Item | 商品 | |
| Products (sidebar heading) | Products | **商品管理** | Today 商品, the same word as Items |
| Option | Option | オプション | |
| Table | Table | テーブル | |
| Dine-in / Takeout | Dine-in / Takeout | 店内 / テイクアウト | |
| Staff call | Call | 呼び出し | Guests: お呼び出し |
| Urgent (an order) | Urgent | 急ぎ | Build: one screen said 至急; unified |
| Cash drawer | Drawer | ドロワー | Build: one string said ドロア; unified |
| Remove from bill (comp) | Remove from bill | 会計から除外 | |
| Sold out | Sold out | 品切れ | |
| Print failed | Print failed | 印刷失敗 | |
| Reprint | Reprint | 再印刷 | |
| Business date | Business date | 営業日 | |
| Net sales | Net sales | 純売上 | |
| Gross sales | Gross sales | 総売上 | |
| Tax included | Tax included | 税込 | |
| Branch | Branch | 店舗 | |
| Audit log | Audit log | 監査ログ | |

## 5. Words that stay in Latin letters

Allowed in a Japanese string and by the template lint
(README §1.6, rule G7): TIMuRu, CloudPRNT, Star mC-Print,
TCP, MAC, IP, QR, CSV, PDF, JST, ID, URL, HTTPS, VPS and HTML
(printer setup and shop content help), X and Z (closing
reports), EN and JA on the language switch (with "English"
on the guest switch), ￥ amounts, and units (px is never
shown). Format examples in a placeholder (a MAC address, an
invoice number, a pickup number) are listed in the lint's
exemptions.
