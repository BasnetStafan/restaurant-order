//! Ordering: table resolution, the shared cart, and order
//! placement. Placement is the load-bearing transaction of
//! the whole system — the order, its snapshot lines and its
//! print jobs commit together, or not at all.

use std::collections::BTreeSet;

use sqlx::PgPool;

use crate::error::AppError;
use crate::messages::{
    CUSTOMER_CART_EMPTY_MESSAGE, CUSTOMER_ITEM_UNAVAILABLE_MESSAGE, CUSTOMER_NOTE_TOO_LONG_MESSAGE,
    CUSTOMER_OPTION_REQUIRED_MESSAGE, CUSTOMER_QUANTITY_RANGE_MESSAGE,
    CUSTOMER_SESSION_FROZEN_MESSAGE, CUSTOMER_TABLE_INACTIVE_MESSAGE,
    CUSTOMER_TABLE_NOT_FOUND_MESSAGE,
};
use crate::models::menu::MenuItem;
use crate::models::ordering::{CartLineWithOptions, LineOption, TableSession};
use crate::models::table::DiningTable;
use crate::repositories::cart_repository::{self, CartOwner};
use crate::repositories::order_repository::{self, NewOrderItem};
use crate::repositories::{
    menu_repository, options_repository, print_job_repository, table_repository,
    table_session_repository,
};
use crate::services::tables_admin::token_hash;

/// Largest quantity accepted in one add.
const MAX_ADD_QUANTITY: i32 = 20;

/// Longest order note accepted, in characters (matches the
/// order forms' maxlength).
const MAX_NOTE_CHARS: usize = 200;

/// Resolves a scanned QR token to its table: unknown token or
/// an inactive table is a refusal (the controller renders the
/// polite error page; the messages differ on purpose — staff
/// can tell a stale QR from a deactivated table).
pub async fn resolve_table(pool: &PgPool, raw_token: &str) -> Result<DiningTable, AppError> {
    match table_repository::find_by_token_hash(pool, &token_hash(raw_token)).await? {
        Some(table) if table.is_active => Ok(table),
        Some(_) => Err(AppError::Conflict(
            CUSTOMER_TABLE_INACTIVE_MESSAGE.to_string(),
        )),
        None => Err(AppError::Conflict(
            CUSTOMER_TABLE_NOT_FOUND_MESSAGE.to_string(),
        )),
    }
}

/// Opens (or rejoins) the table's live session: the scan of a
/// second phone joins the sitting already in progress.
pub async fn open_table_session(pool: &PgPool, table_id: i64) -> Result<TableSession, AppError> {
    table_session_repository::open_for_table(pool, table_id).await
}

/// Validates one add-to-cart and applies it, merging into an
/// existing line when item, note and the chosen option set all
/// match (the standard cart rule: identical lines are one line
/// with a bigger quantity).
pub async fn add_to_cart(
    pool: &PgPool,
    owner: &CartOwner,
    item_id: i64,
    quantity: i32,
    note: Option<&str>,
    chosen_value_ids: &[i64],
) -> Result<(), AppError> {
    if !(1..=MAX_ADD_QUANTITY).contains(&quantity) {
        return Err(AppError::Conflict(
            CUSTOMER_QUANTITY_RANGE_MESSAGE.to_string(),
        ));
    }
    // The bill freeze is enforced HERE, not only in the
    // controllers (M10): every path that puts lines into a
    // table session's cart — menu add, item page, reorder —
    // funnels through this function, and a session that is
    // not open (bill requested, closed, gone) refuses them
    // all the same way. Placement re-checks under its lock,
    // so a refusal here can never be raced into an order.
    if let CartOwner::TableSession(session_id) = owner {
        let session = table_session_repository::find_by_id(pool, *session_id).await?;
        match session {
            Some(session) if session.status == "open" => {}
            _ => {
                return Err(AppError::Conflict(
                    CUSTOMER_SESSION_FROZEN_MESSAGE.to_string(),
                ));
            }
        }
    }
    let item = orderable_item(pool, item_id).await?;
    let chosen = validate_choices(pool, &item, chosen_value_ids).await?;
    let note = note.map(str::trim).filter(|n| !n.is_empty());
    if let Some(n) = note
        && n.chars().count() > MAX_NOTE_CHARS
    {
        return Err(AppError::Conflict(
            CUSTOMER_NOTE_TOO_LONG_MESSAGE.to_string(),
        ));
    }

    let lines = cart_repository::list_lines(pool, owner).await?;
    let chosen_ids: BTreeSet<i64> = chosen.iter().map(|o| o.option_value_id).collect();
    for line in &lines {
        let line_ids: BTreeSet<i64> = line.options.iter().map(|o| o.option_value_id).collect();
        if line.line.item_id == Some(item_id)
            && line.line.note.as_deref() == note
            && line_ids == chosen_ids
        {
            cart_repository::add_quantity(pool, owner, line.line.id, quantity).await?;
            return Ok(());
        }
    }
    let line_id = cart_repository::insert_line(pool, owner, item_id, quantity, note).await?;
    for option in &chosen {
        cart_repository::insert_line_option(
            pool,
            line_id,
            option.option_value_id,
            &option.option_name,
            &option.value_name,
            option.price_delta_yen,
        )
        .await?;
    }
    Ok(())
}

/// Loads an item and proves it can be ordered right now.
async fn orderable_item(pool: &PgPool, item_id: i64) -> Result<MenuItem, AppError> {
    match menu_repository::find_item(pool, item_id).await? {
        Some(item) if item.is_active && !item.is_sold_out => Ok(item),
        _ => Err(AppError::Conflict(
            CUSTOMER_ITEM_UNAVAILABLE_MESSAGE.to_string(),
        )),
    }
}

/// Proves the chosen values cover every option group of the
/// item exactly once, and snapshots them. Option names are
/// snapshotted as registered (Japanese): tickets print
/// registered names by the language rule.
async fn validate_choices(
    pool: &PgPool,
    item: &MenuItem,
    chosen_value_ids: &[i64],
) -> Result<Vec<LineOption>, AppError> {
    let groups = options_repository::list_for_item(pool, item.id, true).await?;
    let mut chosen: Vec<LineOption> = Vec::new();
    for group in &groups {
        let picked: Vec<_> = group
            .values
            .iter()
            .filter(|value| chosen_value_ids.contains(&value.id))
            .collect();
        if picked.len() != 1 {
            return Err(AppError::Conflict(
                CUSTOMER_OPTION_REQUIRED_MESSAGE.to_string(),
            ));
        }
        let value = picked[0];
        chosen.push(LineOption {
            option_value_id: value.id,
            option_name: group.group.name.clone(),
            value_name: value.name.clone(),
            price_delta_yen: value.price_delta_yen,
        });
    }
    // A chosen ID that belongs to no group of this item means
    // the form was tampered with or went stale.
    let covered: BTreeSet<i64> = chosen.iter().map(|o| o.option_value_id).collect();
    if chosen_value_ids.iter().any(|id| !covered.contains(id)) {
        return Err(AppError::Conflict(
            CUSTOMER_OPTION_REQUIRED_MESSAGE.to_string(),
        ));
    }
    Ok(chosen)
}

/// The cart's item count and total (display and the empty
/// check share these).
pub fn cart_totals(lines: &[CartLineWithOptions]) -> (i32, i64) {
    (
        lines.iter().map(|l| l.line.quantity).sum(),
        lines.iter().map(|l| l.line_total_yen()).sum(),
    )
}

/// Places the dine-in order for a table session: one
/// transaction locking the session row, re-checking it is
/// open, snapshotting the cart at current master prices,
/// inserting the order + lines + one print job per printer
/// target present, and clearing the cart.
pub async fn place_dine_in_order(
    pool: &PgPool,
    table_session_id: i64,
    entered_by_staff_id: Option<i64>,
) -> Result<i64, AppError> {
    let owner = CartOwner::TableSession(table_session_id);
    let mut tx = pool.begin().await?;

    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM table_sessions WHERE id = $1 FOR UPDATE")
            .bind(table_session_id)
            .fetch_optional(&mut *tx)
            .await?;
    match status.as_deref() {
        Some("open") => {}
        Some(_) => {
            return Err(AppError::Conflict(
                CUSTOMER_SESSION_FROZEN_MESSAGE.to_string(),
            ));
        }
        None => return Err(AppError::NotFound),
    }

    let lines = cart_repository::list_lines_on(&mut tx, &owner).await?;
    if lines.is_empty() {
        return Err(AppError::Conflict(CUSTOMER_CART_EMPTY_MESSAGE.to_string()));
    }

    let mut new_items: Vec<NewOrderItem> = Vec::new();
    let mut targets: BTreeSet<String> = BTreeSet::new();
    let mut total: i64 = 0;
    for line in &lines {
        // Re-prove orderability inside the transaction: a
        // sold-out flip between cart and placement must refuse
        // the order, not print a ticket the kitchen cannot fill.
        // Custom (ad-hoc) register lines have no master
        // row to re-prove: they were keyed in at the
        // counter and are orderable by construction.
        let orderable: Option<bool> = match line.line.item_id {
            Some(item_id) => {
                sqlx::query_scalar(
                    "SELECT is_active AND NOT is_sold_out FROM menu_items WHERE id = $1",
                )
                .bind(item_id)
                .fetch_optional(&mut *tx)
                .await?
            }
            None => Some(true),
        };
        if orderable != Some(true) {
            return Err(AppError::Conflict(format!(
                "「{}」{}",
                line.line.item_name, CUSTOMER_ITEM_UNAVAILABLE_MESSAGE
            )));
        }
        total += line.line_total_yen();
        targets.insert(line.line.printer_target.clone());
        new_items.push(NewOrderItem {
            item_id: line.line.item_id,
            name: line.line.item_name.clone(),
            name_en: line.line.item_name_en.clone(),
            unit_price_yen: line.unit_price_yen(),
            quantity: line.line.quantity,
            tax_rate: line.effective_tax_rate(),
            line_total_yen: line.line_total_yen(),
            note: line.line.note.clone(),
            printer_target: line.line.printer_target.clone(),
            options: line.options.clone(),
            discount_kind: line.line.discount_kind.clone(),
            discount_value: line.line.discount_value,
            discount_yen: line.line.discount_yen,
            tax_kind: line.line.tax_kind.clone(),
        });
    }

    let order_id = order_repository::insert_order(
        &mut tx,
        "dine_in",
        Some(table_session_id),
        "placed",
        total,
        None,
        entered_by_staff_id,
    )
    .await?;
    for item in &new_items {
        order_repository::insert_order_item(&mut tx, order_id, item).await?;
    }
    for target in &targets {
        print_job_repository::insert_in_tx(&mut tx, Some(order_id), None, target, "kitchen")
            .await?;
    }
    cart_repository::clear_in_tx(&mut tx, table_session_id).await?;
    tx.commit().await?;
    Ok(order_id)
}

/// Places a takeout order from a phone-session cart
/// (Session 4). The pickup number is today's sequence,
/// assigned under an advisory lock so two phones checking
/// out at the same moment never share a number.
///
/// `prepay` is Session 5's KOMOJU path: the order is created
/// awaiting_payment and does NOT print — the payment flow
/// flips it to placed and queues the tickets on capture.
/// Pay-at-pickup orders print in this transaction.
pub async fn place_takeout_order(
    pool: &PgPool,
    cart_key: &str,
    customer_name: &str,
    customer_phone: &str,
    prepay: bool,
    entered_by_staff_id: Option<i64>,
) -> Result<(i64, String), AppError> {
    let (order_id, pickup, _discount_yen) = place_takeout_order_for_owner(
        pool,
        &CartOwner::Key(cart_key.to_string()),
        customer_name,
        customer_phone,
        prepay,
        entered_by_staff_id,
        None,
    )
    .await?;
    Ok((order_id, pickup))
}

/// The takeout placement behind [`place_takeout_order`],
/// owner-based (design section 1.2): the customer flow
/// passes its phone-session Key owner; the register passes
/// its Draft owner, and a placed draft is deleted in the
/// same transaction (its lines were consumed into the
/// order). `bill_discount` is the register's bill-level
/// discount (design section 3.4), resolved here against
/// the cart's rate groups; the order total stored is
/// net lines minus the resolved discount. Returns the
/// order ID, the pickup number and the resolved bill
/// discount in yen.
pub async fn place_takeout_order_for_owner(
    pool: &PgPool,
    owner: &CartOwner,
    customer_name: &str,
    customer_phone: &str,
    prepay: bool,
    entered_by_staff_id: Option<i64>,
    bill_discount: Option<&crate::services::billing_service::BillDiscountInput>,
) -> Result<(i64, String, i64), AppError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(90210)")
        .execute(&mut *tx)
        .await?;

    let lines = cart_repository::list_lines_on(&mut tx, owner).await?;
    if lines.is_empty() {
        return Err(AppError::Conflict(CUSTOMER_CART_EMPTY_MESSAGE.to_string()));
    }

    let mut new_items: Vec<NewOrderItem> = Vec::new();
    let mut targets: BTreeSet<String> = BTreeSet::new();
    let mut total: i64 = 0;
    let mut by_rate: std::collections::BTreeMap<i32, i64> = std::collections::BTreeMap::new();
    for line in &lines {
        // Custom (ad-hoc) register lines: no master row
        // to re-prove (see the dine-in placement).
        let orderable: Option<bool> = match line.line.item_id {
            Some(item_id) => {
                sqlx::query_scalar(
                    "SELECT is_active AND NOT is_sold_out FROM menu_items WHERE id = $1",
                )
                .bind(item_id)
                .fetch_optional(&mut *tx)
                .await?
            }
            None => Some(true),
        };
        if orderable != Some(true) {
            return Err(AppError::Conflict(format!(
                "\u{300c}{}\u{300d}{}",
                line.line.item_name, CUSTOMER_ITEM_UNAVAILABLE_MESSAGE
            )));
        }
        total += line.line_total_yen();
        *by_rate.entry(line.effective_tax_rate()).or_default() += line.line_total_yen();
        targets.insert(line.line.printer_target.clone());
        new_items.push(NewOrderItem {
            item_id: line.line.item_id,
            name: line.line.item_name.clone(),
            name_en: line.line.item_name_en.clone(),
            unit_price_yen: line.unit_price_yen(),
            quantity: line.line.quantity,
            tax_rate: line.effective_tax_rate(),
            line_total_yen: line.line_total_yen(),
            note: line.line.note.clone(),
            printer_target: line.line.printer_target.clone(),
            options: line.options.clone(),
            discount_kind: line.line.discount_kind.clone(),
            discount_value: line.line.discount_value,
            discount_yen: line.line.discount_yen,
            tax_kind: line.line.tax_kind.clone(),
        });
    }

    // Bill discount (design section 3.4): resolved against
    // the net rate groups; the stored order total is the
    // discounted figure every later sum reads.
    let groups: Vec<(i32, i64)> = by_rate.into_iter().collect();
    let (_, resolved_discount) = crate::services::billing_service::distribute_bill_discount(
        &groups,
        bill_discount.map(|d| d.kind.as_str()),
        bill_discount.map(|d| d.value),
    );
    let order_discount = bill_discount.map(|d| order_repository::OrderBillDiscount {
        kind: d.kind.clone(),
        value: d.value,
        resolved_yen: resolved_discount,
        label: d
            .label
            .as_deref()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string),
    });
    let total = total - resolved_discount;

    let sequence = order_repository::count_todays_takeout(&mut tx).await? + 1;
    let pickup_number = format!("T-{sequence:03}");
    let (status, payment_method) = if prepay {
        ("awaiting_payment", "komoju")
    } else {
        ("placed", "pickup")
    };
    let order_id = order_repository::insert_order_with_discount(
        &mut tx,
        "takeout",
        None,
        status,
        total,
        Some(&order_repository::TakeoutPlacement {
            pickup_number: pickup_number.clone(),
            customer_name: customer_name.to_string(),
            customer_phone: customer_phone.to_string(),
            payment_method: payment_method.to_string(),
        }),
        entered_by_staff_id,
        order_discount.as_ref(),
    )
    .await?;
    for item in &new_items {
        order_repository::insert_order_item(&mut tx, order_id, item).await?;
    }
    if !prepay {
        for target in &targets {
            print_job_repository::insert_in_tx(&mut tx, Some(order_id), None, target, "kitchen")
                .await?;
        }
    }
    cart_repository::clear_owner_in_tx(&mut tx, owner).await?;
    if let CartOwner::Draft(draft_id) = owner {
        cart_repository::delete_draft_in_tx(&mut tx, *draft_id).await?;
    }
    tx.commit().await?;
    Ok((order_id, pickup_number, resolved_discount))
}
