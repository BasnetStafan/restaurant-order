## 1. Data
- [x] 1.1 Migration: shop_profile.takeout_enabled (default false), invoice_issuer_name; proven backup first

## 2. Takeout switch
- [x] 2.1 Shop settings switch + note + audit; absent field keeps
- [x] 2.2 Guest gate middleware + not-available page; hide homepage/C-04c/C-07 links
- [x] 2.3 Staff counter-entry gate middleware + page; hide mode button and service pickup table
- [x] 2.4 Suite setup switches takeout on for throwaway branches

## 3. Invoice fields
- [x] 3.1 Issuer name field; registration number warns, never blocks
- [x] 3.2 Formal receipt issuer line; refund slip shop block

## 4. Square
- [x] 4.1 Square bill routes 404 without credentials; sweep for visible Square UI

## 5. Verify
- [x] 5.1 Gate; suites (cms, staff, printing, takeout on/off, square, counter_entry, dine_in, i18n, battery)
- [x] 5.2 Print proof (formal receipt + refund slip, set and empty); browser pass EN/JA 390/768/1440
- [x] 5.3 Release audit + spec + workbook outcomes; cleanup; commit
