-- Migration 22: the shop profile's invoice registration
-- number (review programme RP-14, 2026-11-22).
--
-- The qualified-invoice (適格請求書) issuer registration
-- number (T + 13 digits), printed on the receipt when
-- set. Blank by default: a shop that is not a registered
-- issuer prints no registration line, exactly as before.

ALTER TABLE shop_profile
    ADD COLUMN invoice_registration_number TEXT NOT NULL DEFAULT '';
