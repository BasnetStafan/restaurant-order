-- cleanup_fixtures.sql — restore the showcase dataset.
--
-- Standing test hygiene: after every test battery, the
-- suites leave fixture rows behind (categories, items,
-- tables, and the sessions/orders/payments built on
-- them). This script removes that residue and keeps
-- exactly the specified showcase set.
--
-- The keep-set is an ALLOWLIST, stated in full below:
--   * the 8 menu categories of the showcase menu
--     (branch 1) and the 43 items specified for them,
--     matched as (category name, item name) pairs;
--   * the dining tables Table-1 .. Table-18 (branch 1);
--   * the system categories (is_system): the app itself
--     requires one per branch (the uncategorised
--     bucket), so they stay for that reason only;
--   * the showcase notice ('今月のおすすめ') and the
--     showcase content page (slug 'about'): every other
--     notice and content page is suite residue (the
--     'LK %' test families above all) and is removed.
--     (Added 2026-12-04, usage audit: these families
--     were previously never touched and accumulated
--     across batteries.)
-- Everything else in menu_items / menu_categories /
-- dining_tables is removed, whatever its name looks
-- like, together with the fixture dependents built on
-- it: cart lines and held drafts (and every empty held
-- draft), orders and their
-- lines/options/status events, payments and their
-- alerts, refunds, print jobs for those orders,
-- stock movements, staff calls, table sessions, and
-- option groups left attached to nothing.
--
-- Suite fixture staff accounts and branches are
-- deactivated, never deleted (release audit B7): an
-- account is a fixture when its email is @example.com
-- and carries a run stamp (a run of six or more digits:
-- every suite names its accounts and branches with its
-- run's date or time); a branch when its name carries
-- one. The owner account (id 1) and branch 1 are never
-- touched, and the showcase staff carry no stamp.
-- Requests re-check is_active, so a deactivated
-- fixture's open session stops working at once.
--
-- Never touched: shop profile, printer settings,
-- register closings and cash movements.
--
-- Safety rails: the transaction aborts unless the
-- allowlist matches exactly 43 items, 8 menu
-- categories and 18 tables in the live data, so a
-- renamed showcase row stops the cleanup instead of
-- being deleted. The script is idempotent: a second
-- run removes nothing.
--
-- Applied by scripts/cleanup_fixtures.sh, which takes
-- a restore-proven backup first.

BEGIN;

-- ===== The allowlist =====

CREATE TEMP TABLE keep_category_names (name text PRIMARY KEY) ON COMMIT DROP;
INSERT INTO keep_category_names (name) VALUES
  ('カレー'),
  ('ナン・ライス'),
  ('タンドール'),
  ('前菜'),
  ('ネパール料理'),
  ('セット'),
  ('ドリンク'),
  ('デザート');

CREATE TEMP TABLE keep_items (category_name text, item_name text) ON COMMIT DROP;
INSERT INTO keep_items (category_name, item_name) VALUES
  ('カレー', 'バターチキンカレー'),
  ('カレー', 'チキンカレー'),
  ('カレー', 'マトンカレー'),
  ('カレー', 'キーマカレー'),
  ('カレー', 'シーフードカレー'),
  ('カレー', 'サグパニール'),
  ('カレー', '野菜カレー'),
  ('カレー', 'ダルカレー'),
  ('ナン・ライス', 'プレーンナン'),
  ('ナン・ライス', 'チーズナン'),
  ('ナン・ライス', 'ガーリックナン'),
  ('ナン・ライス', 'バターナン'),
  ('ナン・ライス', 'サフランライス'),
  ('ナン・ライス', 'ジーラライス'),
  ('ナン・ライス', 'チキンビリヤニ'),
  ('タンドール', 'タンドリーチキン'),
  ('タンドール', 'チキンティッカ'),
  ('タンドール', 'シークカバブ'),
  ('タンドール', 'フィッシュティッカ'),
  ('タンドール', 'タンドリーミックスグリル'),
  ('前菜', 'モモ（蒸し）'),
  ('前菜', 'フライドモモ'),
  ('前菜', 'サモサ'),
  ('前菜', 'パコラ'),
  ('前菜', 'パパド'),
  ('ネパール料理', 'ダルバートセット'),
  ('ネパール料理', 'トゥクパ'),
  ('ネパール料理', 'チャウミン'),
  ('ネパール料理', 'セクワ'),
  ('ネパール料理', 'ジョールモモ'),
  ('セット', 'ランチターリーセット'),
  ('セット', 'ディナーターリーセット'),
  ('セット', 'レディースセット'),
  ('セット', 'キッズセット'),
  ('ドリンク', 'マンゴーラッシー'),
  ('ドリンク', 'プレーンラッシー'),
  ('ドリンク', 'マサラチャイ'),
  ('ドリンク', 'ウーロン茶'),
  ('ドリンク', 'ネパールビール'),
  ('ドリンク', 'ククリラム'),
  ('デザート', 'クルフィ'),
  ('デザート', 'グラブジャムン'),
  ('デザート', 'マンゴープリン');

CREATE TEMP TABLE keep_table_labels (label text PRIMARY KEY) ON COMMIT DROP;
INSERT INTO keep_table_labels (label) VALUES
  ('Table-1'), ('Table-2'), ('Table-3'), ('Table-4'),
  ('Table-5'), ('Table-6'), ('Table-7'), ('Table-8'),
  ('Table-9'), ('Table-10'), ('Table-11'), ('Table-12'),
  ('Table-13'), ('Table-14'), ('Table-15'), ('Table-16'),
  ('Table-17'), ('Table-18');

-- ===== The removal sets (everything not allowlisted) =====

CREATE TEMP TABLE doomed_items ON COMMIT DROP AS
  SELECT i.id FROM menu_items i
  WHERE NOT (
    i.branch_id = 1
    AND EXISTS (
      SELECT 1 FROM keep_items k
      JOIN menu_categories c ON c.id = i.category_id
      WHERE k.category_name = c.name
        AND k.item_name = i.name
        AND c.branch_id = 1
    )
  );

CREATE TEMP TABLE doomed_categories ON COMMIT DROP AS
  SELECT id FROM menu_categories
  WHERE NOT is_system
    AND NOT (branch_id = 1 AND name IN (SELECT name FROM keep_category_names));

CREATE TEMP TABLE doomed_tables ON COMMIT DROP AS
  SELECT id FROM dining_tables
  WHERE NOT (branch_id = 1 AND label IN (SELECT label FROM keep_table_labels));

CREATE TEMP TABLE doomed_sessions ON COMMIT DROP AS
  SELECT id FROM table_sessions
  WHERE table_id IN (SELECT id FROM doomed_tables);

-- An order is fixture residue when it sits on a removed
-- session or contains a removed item.
CREATE TEMP TABLE doomed_orders ON COMMIT DROP AS
  SELECT id FROM orders
  WHERE table_session_id IN (SELECT id FROM doomed_sessions)
  UNION
  SELECT order_id FROM order_items
  WHERE item_id IN (SELECT id FROM doomed_items);

CREATE TEMP TABLE doomed_payments ON COMMIT DROP AS
  SELECT id FROM payments
  WHERE order_id IN (SELECT id FROM doomed_orders)
     OR table_session_id IN (SELECT id FROM doomed_sessions);

CREATE TEMP TABLE doomed_refunds ON COMMIT DROP AS
  SELECT id FROM refunds
  WHERE order_id IN (SELECT id FROM doomed_orders)
     OR payment_id IN (SELECT id FROM doomed_payments)
     OR table_session_id IN (SELECT id FROM doomed_sessions);

-- A held register draft is residue when any of its
-- lines names a removed item.
CREATE TEMP TABLE doomed_drafts ON COMMIT DROP AS
  SELECT DISTINCT draft_id AS id FROM cart_lines
  WHERE draft_id IS NOT NULL
    AND item_id IN (SELECT id FROM doomed_items);

CREATE TEMP TABLE keep_notice_titles (title text PRIMARY KEY) ON COMMIT DROP;
INSERT INTO keep_notice_titles (title) VALUES ('今月のおすすめ');

CREATE TEMP TABLE keep_page_slugs (slug text PRIMARY KEY) ON COMMIT DROP;
INSERT INTO keep_page_slugs (slug) VALUES ('about');

CREATE TEMP TABLE doomed_notices ON COMMIT DROP AS
  SELECT id FROM notices
  WHERE title NOT IN (SELECT title FROM keep_notice_titles);

CREATE TEMP TABLE doomed_pages ON COMMIT DROP AS
  SELECT id FROM content_pages
  WHERE slug NOT IN (SELECT slug FROM keep_page_slugs);

-- ===== Safety rails =====

DO $$
BEGIN
  IF (SELECT count(*) FROM menu_items
      WHERE id NOT IN (SELECT id FROM doomed_items)) <> 43 THEN
    RAISE EXCEPTION 'cleanup aborted: allowlist keeps % items, expected 43',
      (SELECT count(*) FROM menu_items
       WHERE id NOT IN (SELECT id FROM doomed_items));
  END IF;
  IF (SELECT count(*) FROM menu_categories
      WHERE branch_id = 1 AND NOT is_system
        AND id NOT IN (SELECT id FROM doomed_categories)) <> 8 THEN
    RAISE EXCEPTION 'cleanup aborted: allowlist keeps % branch-1 menu categories, expected 8',
      (SELECT count(*) FROM menu_categories
       WHERE branch_id = 1 AND NOT is_system
         AND id NOT IN (SELECT id FROM doomed_categories));
  END IF;
  IF (SELECT count(*) FROM dining_tables
      WHERE id NOT IN (SELECT id FROM doomed_tables)) <> 18 THEN
    RAISE EXCEPTION 'cleanup aborted: allowlist keeps % tables, expected 18',
      (SELECT count(*) FROM dining_tables
       WHERE id NOT IN (SELECT id FROM doomed_tables));
  END IF;
  IF (SELECT count(*) FROM notices
      WHERE id NOT IN (SELECT id FROM doomed_notices)) <> 1 THEN
    RAISE EXCEPTION 'cleanup aborted: allowlist keeps % notices, expected 1',
      (SELECT count(*) FROM notices
       WHERE id NOT IN (SELECT id FROM doomed_notices));
  END IF;
  IF (SELECT count(*) FROM content_pages
      WHERE id NOT IN (SELECT id FROM doomed_pages)) <> 1 THEN
    RAISE EXCEPTION 'cleanup aborted: allowlist keeps % content pages, expected 1',
      (SELECT count(*) FROM content_pages
       WHERE id NOT IN (SELECT id FROM doomed_pages));
  END IF;
END $$;

-- What this run removes (the wrapper prints the same
-- figures after the commit, from the live tables).
SELECT 'to remove: items' AS figure, count(*) AS n FROM doomed_items
UNION ALL SELECT 'to remove: categories', count(*) FROM doomed_categories
UNION ALL SELECT 'to remove: tables', count(*) FROM doomed_tables
UNION ALL SELECT 'to remove: sessions', count(*) FROM doomed_sessions
UNION ALL SELECT 'to remove: orders', count(*) FROM doomed_orders
UNION ALL SELECT 'to remove: payments', count(*) FROM doomed_payments
UNION ALL SELECT 'to remove: notices', count(*) FROM doomed_notices
UNION ALL SELECT 'to remove: content pages', count(*) FROM doomed_pages;

-- ===== Removal, in foreign-key order =====

DELETE FROM cart_line_options WHERE cart_line_id IN (
  SELECT id FROM cart_lines
  WHERE item_id IN (SELECT id FROM doomed_items)
     OR table_session_id IN (SELECT id FROM doomed_sessions)
     OR draft_id IN (SELECT id FROM doomed_drafts));

DELETE FROM cart_lines
WHERE item_id IN (SELECT id FROM doomed_items)
   OR table_session_id IN (SELECT id FROM doomed_sessions)
   OR draft_id IN (SELECT id FROM doomed_drafts);

DELETE FROM register_drafts WHERE id IN (SELECT id FROM doomed_drafts);

-- An empty held draft is suite residue too (owner decision
-- 2026-12-12): a real held receipt holds items, so a draft
-- with no cart lines left — after the doomed lines above
-- are gone — is removed. A draft holding any line stays.
DELETE FROM register_drafts d
WHERE NOT EXISTS (SELECT 1 FROM cart_lines cl WHERE cl.draft_id = d.id);

DELETE FROM order_item_options WHERE order_item_id IN (
  SELECT id FROM order_items
  WHERE order_id IN (SELECT id FROM doomed_orders)
     OR item_id IN (SELECT id FROM doomed_items));

-- Square refund requests (phase 5) point at the payment, the
-- bill, its lines and the ledger refund: they go first (their
-- lines cascade).
DELETE FROM square_refund_requests
WHERE payment_id IN (SELECT id FROM doomed_payments)
   OR refund_id IN (SELECT id FROM doomed_refunds)
   OR order_id IN (SELECT id FROM doomed_orders)
   OR table_session_id IN (SELECT id FROM doomed_sessions)
   OR id IN (SELECT request_id FROM square_refund_request_items
             WHERE order_item_id IN (
               SELECT id FROM order_items
               WHERE order_id IN (SELECT id FROM doomed_orders)
                  OR item_id IN (SELECT id FROM doomed_items)));

DELETE FROM refund_items
WHERE refund_id IN (SELECT id FROM doomed_refunds)
   OR order_item_id IN (
     SELECT id FROM order_items
     WHERE order_id IN (SELECT id FROM doomed_orders)
        OR item_id IN (SELECT id FROM doomed_items));

DELETE FROM print_jobs
WHERE order_id IN (SELECT id FROM doomed_orders)
   OR table_session_id IN (SELECT id FROM doomed_sessions)
   OR refund_id IN (SELECT id FROM doomed_refunds);

DELETE FROM refunds WHERE id IN (SELECT id FROM doomed_refunds);

DELETE FROM payment_alerts
WHERE payment_id IN (SELECT id FROM doomed_payments);

DELETE FROM payments WHERE id IN (SELECT id FROM doomed_payments);

DELETE FROM order_status_events
WHERE order_id IN (SELECT id FROM doomed_orders);

DELETE FROM stock_movements
WHERE item_id IN (SELECT id FROM doomed_items)
   OR order_id IN (SELECT id FROM doomed_orders);

DELETE FROM order_items
WHERE order_id IN (SELECT id FROM doomed_orders)
   OR item_id IN (SELECT id FROM doomed_items);

-- Saved bill-discount shares (DV-1) belong to their orders.
DELETE FROM order_discount_shares
WHERE order_id IN (SELECT id FROM doomed_orders);

DELETE FROM orders WHERE id IN (SELECT id FROM doomed_orders);

DELETE FROM staff_calls
WHERE table_session_id IN (SELECT id FROM doomed_sessions);

DELETE FROM table_sessions WHERE id IN (SELECT id FROM doomed_sessions);

DELETE FROM item_option_attachments
WHERE item_id IN (SELECT id FROM doomed_items);

-- Option groups that were attached only to removed
-- items: their values go too, unless a surviving cart
-- line still references them. (Order lines snapshot
-- option names and prices, so they hold no reference
-- to break.)
DELETE FROM option_values
WHERE group_id IN (
    SELECT g.id FROM option_groups g
    WHERE NOT EXISTS (
      SELECT 1 FROM item_option_attachments a WHERE a.group_id = g.id))
  AND id NOT IN (SELECT option_value_id FROM cart_line_options);

DELETE FROM option_groups g
WHERE NOT EXISTS (
    SELECT 1 FROM item_option_attachments a WHERE a.group_id = g.id)
  AND NOT EXISTS (
    SELECT 1 FROM option_values v WHERE v.group_id = g.id);

DELETE FROM menu_items WHERE id IN (SELECT id FROM doomed_items);

-- Category parent links inside the removal set are
-- cleared first so the delete order cannot matter.
UPDATE menu_categories SET parent_id = NULL
WHERE id IN (SELECT id FROM doomed_categories);

DELETE FROM menu_categories WHERE id IN (SELECT id FROM doomed_categories);

DELETE FROM dining_tables WHERE id IN (SELECT id FROM doomed_tables);

-- Notices and content pages have no dependents.
DELETE FROM notices WHERE id IN (SELECT id FROM doomed_notices);

DELETE FROM content_pages WHERE id IN (SELECT id FROM doomed_pages);

-- Fixture accounts and branches (release audit B7).
UPDATE staff SET is_active = false
WHERE is_active
  AND id <> 1
  AND email LIKE '%@example.com'
  AND email ~ '[0-9]{6,}';

UPDATE branches SET is_active = false
WHERE is_active
  AND id <> 1
  AND name ~ '[0-9]{6,}';

DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM staff WHERE id = 1 AND is_active)
     OR NOT EXISTS (SELECT 1 FROM branches WHERE id = 1 AND is_active) THEN
    RAISE EXCEPTION 'cleanup would leave the owner account or branch 1 inactive';
  END IF;
END $$;

COMMIT;
