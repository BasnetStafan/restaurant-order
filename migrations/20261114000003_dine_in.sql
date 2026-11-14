-- Session 2: dine-in ordering.
--
-- Item options (single-select groups per item, e.g. size),
-- table sessions, the shared cart, orders with snapshot lines,
-- and the print_jobs table (rows are inserted by order
-- placement from this session on; the worker arrives in
-- Session 3).

CREATE TABLE item_options (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    item_id BIGINT NOT NULL REFERENCES menu_items (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    name_en TEXT,
    display_order INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT
);

CREATE INDEX idx_item_options_item ON item_options (item_id, display_order, id);

CREATE TRIGGER trg_item_options_set_updated_at
    BEFORE UPDATE ON item_options
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE item_option_values (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    option_id BIGINT NOT NULL REFERENCES item_options (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    name_en TEXT,
    price_delta_yen BIGINT NOT NULL DEFAULT 0,
    display_order INTEGER NOT NULL DEFAULT 0,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT
);

CREATE INDEX idx_item_option_values_option ON item_option_values (option_id, display_order, id);

CREATE TRIGGER trg_item_option_values_set_updated_at
    BEFORE UPDATE ON item_option_values
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE table_sessions (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    table_id BIGINT NOT NULL REFERENCES dining_tables (id),
    status TEXT NOT NULL DEFAULT 'open'
        CHECK (status IN ('open', 'bill_requested', 'closed')),
    opened_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    closed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- At most one live session per table: the second phone to scan
-- joins the first one's session instead of opening a rival.
CREATE UNIQUE INDEX uq_table_sessions_live
    ON table_sessions (table_id) WHERE status IN ('open', 'bill_requested');

CREATE TRIGGER trg_table_sessions_set_updated_at
    BEFORE UPDATE ON table_sessions
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- One cart table for both flows: dine-in lines hang off the
-- table session (shared by every phone at the table), takeout
-- lines off a cart key held in the phone session (Session 4).
-- Exactly one owner per line.
CREATE TABLE cart_lines (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    table_session_id BIGINT REFERENCES table_sessions (id) ON DELETE CASCADE,
    cart_key TEXT,
    item_id BIGINT NOT NULL REFERENCES menu_items (id),
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    note TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((table_session_id IS NOT NULL) <> (cart_key IS NOT NULL))
);

CREATE INDEX idx_cart_lines_table_session ON cart_lines (table_session_id, id);
CREATE INDEX idx_cart_lines_cart_key ON cart_lines (cart_key, id);

CREATE TRIGGER trg_cart_lines_set_updated_at
    BEFORE UPDATE ON cart_lines
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE cart_line_options (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    cart_line_id BIGINT NOT NULL REFERENCES cart_lines (id) ON DELETE CASCADE,
    option_value_id BIGINT NOT NULL REFERENCES item_option_values (id),
    option_name TEXT NOT NULL,
    value_name TEXT NOT NULL,
    price_delta_yen BIGINT NOT NULL DEFAULT 0
);

CREATE INDEX idx_cart_line_options_line ON cart_line_options (cart_line_id, id);

CREATE TABLE orders (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('dine_in', 'takeout')),
    table_session_id BIGINT REFERENCES table_sessions (id),
    status TEXT NOT NULL DEFAULT 'placed'
        CHECK (status IN ('placed', 'cooking', 'served', 'ready', 'picked_up',
                          'cancelled', 'awaiting_payment')),
    total_yen BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by BIGINT
);

CREATE INDEX idx_orders_table_session ON orders (table_session_id, id);
CREATE INDEX idx_orders_created ON orders (created_at, id);

CREATE TRIGGER trg_orders_set_updated_at
    BEFORE UPDATE ON orders
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Order lines are snapshots: name, price and tax class as they
-- were at placement, so a later menu edit never rewrites what
-- a customer ordered or owes.
CREATE TABLE order_items (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    order_id BIGINT NOT NULL REFERENCES orders (id) ON DELETE CASCADE,
    item_id BIGINT REFERENCES menu_items (id),
    name TEXT NOT NULL,
    name_en TEXT,
    unit_price_yen BIGINT NOT NULL,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    tax_rate INTEGER NOT NULL,
    line_total_yen BIGINT NOT NULL,
    note TEXT
);

CREATE INDEX idx_order_items_order ON order_items (order_id, id);

CREATE TABLE order_item_options (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    order_item_id BIGINT NOT NULL REFERENCES order_items (id) ON DELETE CASCADE,
    option_name TEXT NOT NULL,
    value_name TEXT NOT NULL,
    price_delta_yen BIGINT NOT NULL DEFAULT 0
);

CREATE INDEX idx_order_item_options_line ON order_item_options (order_item_id, id);

-- Print jobs are inserted in the SAME transaction as order
-- placement: no order exists without its tickets. The worker
-- (Session 3) claims pending rows; kind names what the paper
-- is ('kitchen' ticket, 'receipt', 'reprint' of either -
-- target says where it goes).
CREATE TABLE print_jobs (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    order_id BIGINT REFERENCES orders (id),
    table_session_id BIGINT REFERENCES table_sessions (id),
    target TEXT NOT NULL CHECK (target IN ('kitchen', 'counter')),
    kind TEXT NOT NULL CHECK (kind IN ('kitchen', 'receipt', 'reprint')),
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'printed', 'failed')),
    attempts INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    printed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_print_jobs_pending ON print_jobs (status, id);

CREATE TRIGGER trg_print_jobs_set_updated_at
    BEFORE UPDATE ON print_jobs
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
