//! Ordering: table resolution, the shared cart, and order
//! placement. Placement is the load-bearing transaction of
//! the whole system — the order, its snapshot lines and its
//! print jobs commit together, or not at all.

use std::collections::BTreeSet;

use sqlx::PgPool;

use crate::error::AppError;
use crate::messages::{
    CUSTOMER_CART_CHANGED_MESSAGE, CUSTOMER_CART_EMPTY_MESSAGE, CUSTOMER_CONFIRM_TOTAL_MESSAGE,
    CUSTOMER_ITEM_UNAVAILABLE_MESSAGE, CUSTOMER_NOTE_TOO_LONG_MESSAGE,
    CUSTOMER_OPTION_REQUIRED_MESSAGE, CUSTOMER_ORDER_ALREADY_SENT_MESSAGE,
    CUSTOMER_QUANTITY_RANGE_MESSAGE, CUSTOMER_SESSION_FROZEN_MESSAGE,
    CUSTOMER_TABLE_INACTIVE_MESSAGE, CUSTOMER_TABLE_NOT_FOUND_MESSAGE,
    CUSTOMER_TOTAL_CHANGED_MESSAGE, customer_item_unavailable_message,
    customer_option_missing_message,
};
use crate::models::menu::MenuItem;
use crate::models::ordering::{CartLineWithOptions, LineOption, TableSession};
use crate::models::table::DiningTable;
use crate::repositories::cart_repository::{self, CartOwner};
use crate::repositories::order_repository::{self, NewOrderItem};
use crate::repositories::{
    branch_repository, menu_repository, options_repository, stock_repository, table_repository,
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
        // A table on an inactive branch refuses exactly
        // like an inactive table (W1): the branch is the
        // table's, resolved from the row, never from the
        // request.
        Some(table)
            if table.is_active && branch_repository::is_active(pool, table.branch_id).await? =>
        {
            Ok(table)
        }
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

/// What one add-to-cart really did. A line holds at most
/// [`cart_repository::MAX_LINE_QUANTITY`], so an add that merges
/// into a line near that number adds less than was asked, or
/// nothing; the caller must say so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Added {
    /// The quantity asked for.
    pub requested: i32,
    /// The quantity that went into the cart (0 when the line was
    /// already full).
    pub added: i32,
}

/// Validates one add-to-cart and applies it, merging into an
/// existing line when item, note and the chosen option set all
/// match (the standard cart rule: identical lines are one line
/// with a bigger quantity). Returns how many were really added.
pub async fn add_to_cart(
    pool: &PgPool,
    owner: &CartOwner,
    item_id: i64,
    quantity: i32,
    note: Option<&str>,
    chosen_value_ids: &[i64],
) -> Result<Added, AppError> {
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
    // The cart's branch (W1): the item must belong to
    // the same branch as the cart's owner — a session's
    // branch, a draft's branch, or the default branch
    // for a phone takeout cart.
    let branch_id = match owner {
        CartOwner::TableSession(session_id) => {
            let session = table_session_repository::find_by_id(pool, *session_id).await?;
            match session {
                Some(session) if session.status == "open" && session.voided_at.is_none() => {
                    session.branch_id
                }
                _ => {
                    return Err(AppError::Conflict(
                        CUSTOMER_SESSION_FROZEN_MESSAGE.to_string(),
                    ));
                }
            }
        }
        CartOwner::Draft(draft_id) => {
            let draft = cart_repository::find_draft(pool, *draft_id)
                .await?
                .ok_or(AppError::NotFound)?;
            draft.branch_id
        }
        CartOwner::Key(key) => takeout_cart_branch(pool, key).await?,
    };
    let item = orderable_item(pool, branch_id, item_id).await?;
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
    // W6 quantity gate: a tracked item's stock must
    // cover everything this cart already holds of it
    // plus this add — option variants are separate
    // lines but share one physical stock. Placement
    // re-proves it under its transaction (the decrement
    // is the authoritative check); this keeps the
    // refusal early and in the same wording.
    if let Some(stock) = item.stock_quantity {
        let held: i64 = lines
            .iter()
            .filter(|line| line.line.item_id == Some(item_id))
            .map(|line| i64::from(line.line.quantity))
            .sum();
        if held + i64::from(quantity) > stock {
            return Err(AppError::Conflict(customer_item_unavailable_message(
                &item.name,
                item.name_en.as_deref(),
            )));
        }
    }
    let chosen_ids: BTreeSet<i64> = chosen.iter().map(|o| o.option_value_id).collect();
    for line in &lines {
        let line_ids: BTreeSet<i64> = line.options.iter().map(|o| o.option_value_id).collect();
        if line.line.item_id == Some(item_id)
            && line.line.note.as_deref() == note
            && line_ids == chosen_ids
        {
            // The line can be gone by now (another phone removed
            // it, or its order went in): then this is a new line.
            if let Some(added) =
                cart_repository::add_quantity(pool, owner, line.line.id, quantity).await?
            {
                return Ok(Added {
                    requested: quantity,
                    added,
                });
            }
        }
    }
    let line_id = cart_repository::insert_line(pool, owner, item_id, quantity, note).await?;
    for option in &chosen {
        cart_repository::insert_line_option(pool, line_id, option).await?;
    }
    Ok(Added {
        requested: quantity,
        added: quantity,
    })
}

/// Loads an item and proves it can be ordered right now.
async fn orderable_item(pool: &PgPool, branch_id: i64, item_id: i64) -> Result<MenuItem, AppError> {
    // W5: orderability is the shared availability
    // predicate (active chain + sold-out + the item's and
    // its category's windows at JST now), so a cart add
    // can never disagree with the menu displays.
    let item = menu_repository::find_item_in_branch(pool, branch_id, item_id)
        .await?
        .ok_or_else(|| AppError::Conflict(CUSTOMER_ITEM_UNAVAILABLE_MESSAGE.to_string()))?;
    let unavailable = || {
        AppError::Conflict(customer_item_unavailable_message(
            &item.name,
            item.name_en.as_deref(),
        ))
    };
    let category = menu_repository::find_category(pool, item.category_id)
        .await?
        .ok_or_else(unavailable)?;
    let parent = match category.parent_id {
        Some(parent_id) => menu_repository::find_category(pool, parent_id).await?,
        None => None,
    };
    let now = crate::models::jst::jst_now();
    if menu_repository::availability_at(&item, &category, parent.as_ref(), now)
        == menu_repository::Availability::Orderable
    {
        Ok(item)
    } else {
        Err(unavailable())
    }
}

/// Proves the chosen values satisfy every option group's
/// selection rules (W5 bounds; a group without rules still
/// demands exactly one pick, the original behaviour), and
/// snapshots them. Option names are snapshotted as
/// registered (Japanese) and in English, so the English
/// order slip (owner decision 2026-12-12) can print them.
async fn validate_choices(
    pool: &PgPool,
    item: &MenuItem,
    chosen_value_ids: &[i64],
) -> Result<Vec<LineOption>, AppError> {
    let groups = options_repository::list_for_item(pool, item.id, true).await?;
    // Duplicate submitted values count once (W5): a
    // multi-select form can repeat a value, and the pick
    // count is about distinct values.
    let submitted: BTreeSet<i64> = chosen_value_ids.iter().copied().collect();
    let mut chosen: Vec<LineOption> = Vec::new();
    for group in &groups {
        let picked: Vec<_> = group
            .values
            .iter()
            .filter(|value| submitted.contains(&value.id))
            .collect();
        // W5 bounds (workbook section 2): an empty pick
        // below the minimum keeps the original "choose one"
        // refusal, naming the group; a partial pick states the
        // minimum, an over-pick the maximum — each composed with
        // the group name so every surface can localize it.
        let (min, max) = group.group.effective_bounds(group.is_required);
        if picked.len() < min {
            if picked.is_empty() {
                return Err(AppError::Conflict(customer_option_missing_message(
                    &group.group.name,
                    group.group.name_en.as_deref(),
                )));
            }
            return Err(AppError::Conflict(
                crate::messages::customer_option_min_message(
                    &group.group.name,
                    group.group.name_en.as_deref(),
                    min,
                ),
            ));
        }
        if let Some(max) = max
            && picked.len() > max
        {
            return Err(AppError::Conflict(
                crate::messages::customer_option_max_message(
                    &group.group.name,
                    group.group.name_en.as_deref(),
                    max,
                ),
            ));
        }
        for value in picked {
            chosen.push(LineOption {
                option_value_id: value.id,
                option_name: group.group.name.clone(),
                value_name: value.name.clone(),
                price_delta_yen: value.price_delta_yen,
                option_name_en: group.group.name_en.clone(),
                value_name_en: value.name_en.clone(),
            });
        }
    }
    // A chosen ID that belongs to no group of this item means
    // the form was tampered with or went stale.
    let covered: BTreeSet<i64> = chosen.iter().map(|o| o.option_value_id).collect();
    if submitted.iter().any(|id| !covered.contains(id)) {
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

/// The shared cart's signature (UX-G5): the line count, the
/// total quantity, the highest line ID, the newest line time
/// and the ID-weighted quantity sum, all read from the lines
/// themselves (no new data). Two phones at a table compare it
/// to notice each other's changes; the review sheet (UX-G4)
/// carries it so a placement can prove the cart is the one
/// the guest reviewed. The weighted sum catches a +1 on one
/// line and a -1 on another between two looks.
pub fn cart_signature(lines: &[CartLineWithOptions]) -> String {
    let count = lines.len();
    let quantity: i64 = lines.iter().map(|l| i64::from(l.line.quantity)).sum();
    let highest = lines.iter().map(|l| l.line.id).max().unwrap_or(0);
    let newest = lines
        .iter()
        .map(|l| l.line.created_at.timestamp_micros())
        .max()
        .unwrap_or(0);
    let weighted: i64 = lines
        .iter()
        .map(|l| l.line.id.wrapping_mul(i64::from(l.line.quantity)))
        .fold(0i64, i64::wrapping_add);
    format!("{count}.{quantity}.{highest}.{newest}.{weighted}")
}

/// What the person sending an order confirmed on their screen,
/// compared with the cart inside the placement transaction
/// (rule CF-D3): nobody is charged a total they did not see.
/// `total_yen` is always the cart's total as [`cart_totals`]
/// gives it, before any bill discount.
#[derive(Debug, Clone, Copy)]
pub enum Confirmed<'a> {
    /// A guest's phone, dine-in or takeout. The page posts the
    /// total it showed; any difference, up or down, sends nothing
    /// and asks the guest to confirm again, and so does a post
    /// without a total (a page from before the rule).
    Guest {
        /// The cart signature ([`cart_signature`]) the page was
        /// rendered with; None where only one phone holds the cart.
        signature: Option<&'a str>,
        /// The total the page showed.
        total_yen: Option<i64>,
    },
    /// Staff at the counter: a total is compared when the screen
    /// posts one, and not required.
    Staff {
        /// The total the screen showed, if it posted one.
        total_yen: Option<i64>,
    },
}

impl Confirmed<'_> {
    /// Refuses the placement when these lines are not what was
    /// confirmed.
    fn check(&self, lines: &[CartLineWithOptions]) -> Result<(), AppError> {
        let refuse = |message: &str| Err(AppError::Conflict(message.to_string()));
        let (signature, confirmed) = match self {
            Self::Guest {
                total_yen: None, ..
            } => return refuse(CUSTOMER_CONFIRM_TOTAL_MESSAGE),
            Self::Guest {
                signature,
                total_yen,
            } => (*signature, *total_yen),
            Self::Staff { total_yen } => (None, *total_yen),
        };
        // UQ-3 (a): another phone changed the cart since. Checked
        // first, because it also explains a different total.
        if signature.is_some_and(|expected| cart_signature(lines) != expected) {
            return refuse(CUSTOMER_CART_CHANGED_MESSAGE);
        }
        if confirmed.is_some_and(|total| total != cart_totals(lines).1) {
            return refuse(CUSTOMER_TOTAL_CHANGED_MESSAGE);
        }
        Ok(())
    }
}

/// The newest line time a [`cart_signature`] carries.
fn signature_time(signature: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    let micros = signature.split('.').nth(3)?.parse::<i64>().ok()?;
    chrono::DateTime::from_timestamp_micros(micros)
}

/// The lines of a cart that cannot be ordered right now (sold
/// out, off the menu, outside their hours, or more than the stock
/// left), by line ID: the cart page marks them, so the guest sees
/// which dish to change. Placement re-proves all of it.
pub async fn unavailable_lines(
    pool: &PgPool,
    branch_id: i64,
    lines: &[CartLineWithOptions],
) -> Result<BTreeSet<i64>, AppError> {
    let mut conn = pool.acquire().await?;
    let now = crate::models::jst::jst_now();
    let mut unavailable = BTreeSet::new();
    for line in lines {
        let Some(item_id) = line.line.item_id else {
            continue;
        };
        let wanted: i64 = lines
            .iter()
            .filter(|other| other.line.item_id == Some(item_id))
            .map(|other| i64::from(other.line.quantity))
            .sum();
        let orderable = menu_repository::orderability_on(&mut conn, branch_id, item_id)
            .await?
            .is_some_and(|row| {
                row.availability(now) == menu_repository::Availability::Orderable
                    && row.stock_quantity.is_none_or(|stock| wanted <= stock)
            });
        if !orderable {
            unavailable.insert(line.line.id);
        }
    }
    Ok(unavailable)
}

/// Places the dine-in order for a table session: one
/// transaction locking the session row, re-checking it is
/// open, snapshotting the cart at current master prices,
/// inserting the order + lines + one print job per printer
/// target present, and clearing the cart.
/// `confirmed` is what the sender saw (the review sheet, UX-G4);
/// a cart or a total that differs from it sends nothing.
pub async fn place_dine_in_order(
    pool: &PgPool,
    table_session_id: i64,
    entered_by_staff_id: Option<i64>,
    phone_id: Option<i64>,
    confirmed: &Confirmed<'_>,
) -> Result<i64, AppError> {
    let owner = CartOwner::TableSession(table_session_id);
    let mut tx = pool.begin().await?;

    let status: Option<(String, i64)> =
        sqlx::query_as("SELECT status, branch_id FROM table_sessions WHERE id = $1 FOR UPDATE")
            .bind(table_session_id)
            .fetch_optional(&mut *tx)
            .await?;
    let branch_id = match status
        .as_ref()
        .map(|(status, branch)| (status.as_str(), *branch))
    {
        Some(("open", branch_id)) => branch_id,
        Some(_) => {
            return Err(AppError::Conflict(
                CUSTOMER_SESSION_FROZEN_MESSAGE.to_string(),
            ));
        }
        None => return Err(AppError::NotFound),
    };
    // KR-1: a phone's round re-proves the phone's right under the
    // session lock, so a staff removal between the guest's tap and
    // this transaction refuses the round (counter entry passes no
    // phone and needs no right).
    if let Some(phone_id) = phone_id
        && !crate::repositories::table_phone_repository::is_live_on(
            &mut tx,
            phone_id,
            table_session_id,
        )
        .await?
    {
        return Err(AppError::Conflict(
            crate::messages::CUSTOMER_VISIT_ENDED_MESSAGE.to_string(),
        ));
    }

    let lines = cart_repository::list_lines_on(&mut tx, &owner).await?;
    if lines.is_empty() {
        // Two phones sending at once, or a page sent twice: the
        // reviewed lines are gone because their order went in.
        if let Confirmed::Guest {
            signature: Some(signature),
            ..
        } = confirmed
            && let Some(reviewed) = signature_time(signature)
        {
            let sent: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM orders \
                 WHERE table_session_id = $1 AND created_at >= $2)",
            )
            .bind(table_session_id)
            .bind(reviewed)
            .fetch_one(&mut *tx)
            .await?;
            if sent {
                return Err(AppError::Conflict(
                    CUSTOMER_ORDER_ALREADY_SENT_MESSAGE.to_string(),
                ));
            }
        }
        return Err(AppError::Conflict(CUSTOMER_CART_EMPTY_MESSAGE.to_string()));
    }
    // These are the lines this transaction would place, at the
    // prices it would charge.
    confirmed.check(&lines)?;

    let mut new_items: Vec<NewOrderItem> = Vec::new();
    let mut targets: BTreeSet<String> = BTreeSet::new();
    let mut total: i64 = 0;
    // W6: the tracked lines this placement will
    // decrement, collected during the re-check below.
    let mut stock_lines: Vec<StockLine> = Vec::new();
    for line in &lines {
        // Re-prove orderability inside the transaction: a
        // sold-out flip between cart and placement must refuse
        // the order, not print a ticket the kitchen cannot fill.
        // Custom (ad-hoc) register lines have no master
        // row to re-prove: they were keyed in at the
        // counter and are orderable by construction.
        // W5: the re-check is the full availability
        // predicate (active chain + sold-out + windows),
        // read on this transaction's connection.
        let orderable = match line.line.item_id {
            Some(item_id) => {
                match menu_repository::orderability_on(&mut tx, branch_id, item_id).await? {
                    Some(row) => {
                        let orderable = row.availability(crate::models::jst::jst_now())
                            == menu_repository::Availability::Orderable;
                        if orderable && row.stock_quantity.is_some() {
                            stock_lines.push(StockLine {
                                item_id,
                                quantity: line.line.quantity,
                                name: line.line.item_name.clone(),
                                name_en: line.line.item_name_en.clone(),
                            });
                        }
                        orderable
                    }
                    None => false,
                }
            }
            None => true,
        };
        if !orderable {
            return Err(AppError::Conflict(customer_item_unavailable_message(
                &line.line.item_name,
                line.line.item_name_en.as_deref(),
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
            tax_kind: Some(line.line.mode.clone()),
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
        branch_id,
    )
    .await?;
    if let Some(phone_id) = phone_id {
        crate::repositories::table_phone_repository::set_order_phone(&mut tx, order_id, phone_id)
            .await?;
    }
    for item in &new_items {
        order_repository::insert_order_item(&mut tx, order_id, item).await?;
    }
    decrement_stock_lines(
        &mut tx,
        branch_id,
        order_id,
        entered_by_staff_id,
        &mut stock_lines,
    )
    .await?;
    for target in &targets {
        crate::services::print_service::queue_in_tx(
            &mut tx,
            branch_id,
            Some(order_id),
            None,
            target,
            "kitchen",
        )
        .await?;
    }
    cart_repository::clear_in_tx(&mut tx, table_session_id).await?;
    tx.commit().await?;
    Ok(order_id)
}

/// Places a takeout order from a phone-session cart
/// (Session 4). The pickup number is today's sequence,
/// assigned under an advisory lock so two phones checking
/// out at the same moment never share a number. The order
/// is paid at pickup and its tickets are queued in this
/// transaction. `confirmed` is what the checkout page showed.
pub async fn place_takeout_order(
    pool: &PgPool,
    cart_key: &str,
    customer_name: &str,
    customer_phone: &str,
    entered_by_staff_id: Option<i64>,
    confirmed: &Confirmed<'_>,
) -> Result<(i64, String), AppError> {
    let (order_id, pickup, _discount_yen) = place_takeout_order_for_owner(
        pool,
        &CartOwner::Key(cart_key.to_string()),
        customer_name,
        customer_phone,
        entered_by_staff_id,
        None,
        None,
        confirmed,
    )
    .await?;
    Ok((order_id, pickup))
}

/// A register "Pay now" tender (DV-19): the takeout order
/// is paid in full at the counter inside its own placement
/// transaction.
#[derive(Debug, Clone)]
pub struct CounterTender {
    /// cash / card_external.
    pub method: String,
    /// Cash handed over (cash only).
    pub tendered_yen: Option<i64>,
    /// An amount the form posted, if any. The server's own
    /// total is always the amount; a different posted amount
    /// refuses the whole placement (SA-19-07).
    pub claimed_amount_yen: Option<i64>,
}

/// Pay-now refusal: cash without the tendered amount.
pub const PAY_NOW_TENDERED_MISSING: &str = "pay-now:tendered-missing";
/// Pay-now refusal: a posted amount that is not the total.
pub const PAY_NOW_MISMATCH: &str = "pay-now:mismatch";
/// Pay-now refusal prefix: cash short; followed by
/// "{tendered}:{total}".
pub const PAY_NOW_SHORT_PREFIX: &str = "pay-now:short:";
/// Pay-now refusal: an unknown tender method.
pub const PAY_NOW_METHOD: &str = "pay-now:method";
/// Pay-now refusal: the business day is already Z-closed,
/// so no payment may land on it (WQ-3).
pub const PAY_NOW_DAY_CLOSED: &str = "pay-now:day-closed";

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
///
/// With a `tender` (DV-19 Pay now) the same transaction also
/// records the captured payment for the server's total and
/// queues the receipt, plus a drawer job for cash. Any
/// refusal (sold out, stock, short cash, a mismatched
/// amount) rolls back with no order and no payment.
/// `confirmed` is what the sender saw; a cart total that differs
/// from it refuses the placement.
#[allow(clippy::too_many_arguments)]
pub async fn place_takeout_order_for_owner(
    pool: &PgPool,
    owner: &CartOwner,
    customer_name: &str,
    customer_phone: &str,
    entered_by_staff_id: Option<i64>,
    bill_discount: Option<&crate::services::billing_service::BillDiscountInput>,
    tender: Option<&CounterTender>,
    confirmed: &Confirmed<'_>,
) -> Result<(i64, String, i64), AppError> {
    // The order's branch (W1): a draft's branch for the
    // register, the cart's own branch for a phone cart (DV-5).
    let branch_id = match owner {
        CartOwner::Draft(draft_id) => {
            cart_repository::find_draft(pool, *draft_id)
                .await?
                .ok_or(AppError::NotFound)?
                .branch_id
        }
        CartOwner::Key(key) => takeout_cart_branch(pool, key).await?,
        _ => branch_repository::default_branch_id(pool).await?,
    };
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(90210)")
        .execute(&mut *tx)
        .await?;

    let lines = cart_repository::list_lines_on(&mut tx, owner).await?;
    if lines.is_empty() {
        return Err(AppError::Conflict(CUSTOMER_CART_EMPTY_MESSAGE.to_string()));
    }
    confirmed.check(&lines)?;

    let mut new_items: Vec<NewOrderItem> = Vec::new();
    let mut targets: BTreeSet<String> = BTreeSet::new();
    let mut total: i64 = 0;
    let mut by_rate: std::collections::BTreeMap<i32, i64> = std::collections::BTreeMap::new();
    // W6: the tracked lines this placement decrements
    // (see the dine-in placement).
    let mut stock_lines: Vec<StockLine> = Vec::new();
    for line in &lines {
        // Custom (ad-hoc) register lines: no master row
        // to re-prove (see the dine-in placement).
        // W5: the re-check is the full availability
        // predicate (active chain + sold-out + windows),
        // read on this transaction's connection.
        let orderable = match line.line.item_id {
            Some(item_id) => {
                match menu_repository::orderability_on(&mut tx, branch_id, item_id).await? {
                    Some(row) => {
                        let orderable = row.availability(crate::models::jst::jst_now())
                            == menu_repository::Availability::Orderable;
                        if orderable && row.stock_quantity.is_some() {
                            stock_lines.push(StockLine {
                                item_id,
                                quantity: line.line.quantity,
                                name: line.line.item_name.clone(),
                                name_en: line.line.item_name_en.clone(),
                            });
                        }
                        orderable
                    }
                    None => false,
                }
            }
            None => true,
        };
        if !orderable {
            return Err(AppError::Conflict(customer_item_unavailable_message(
                &line.line.item_name,
                line.line.item_name_en.as_deref(),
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
            tax_kind: Some(line.line.mode.clone()),
        });
    }

    // Bill discount (design section 3.4): resolved against
    // the net rate groups; the stored order total is the
    // discounted figure every later sum reads.
    let groups: Vec<(i32, i64)> = by_rate.into_iter().collect();
    let (distributed, resolved_discount) =
        crate::services::billing_service::distribute_bill_discount(
            &groups,
            bill_discount.map(|d| d.kind.as_str()),
            bill_discount.map(|d| d.value),
        );
    let discount_by_rate: Vec<(i32, i64)> = distributed
        .iter()
        .map(|(rate, discount, _)| (*rate, *discount))
        .collect();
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

    let sequence = order_repository::next_pickup_sequence(&mut tx, branch_id).await?;
    let pickup_number = format!("T-{sequence:03}");
    let order_id = order_repository::insert_order_with_discount(
        &mut tx,
        "takeout",
        None,
        "placed",
        total,
        Some(&order_repository::TakeoutPlacement {
            pickup_number: pickup_number.clone(),
            customer_name: customer_name.to_string(),
            customer_phone: customer_phone.to_string(),
            payment_method: "pickup".to_string(),
        }),
        entered_by_staff_id,
        order_discount.as_ref(),
        branch_id,
    )
    .await?;
    for item in &new_items {
        order_repository::insert_order_item(&mut tx, order_id, item).await?;
    }
    // DV-1: a takeout order is its own bill, so each rate's
    // resolved discount is saved as its share.
    crate::services::discount_shares::write_for_order_in_tx(&mut tx, order_id, &discount_by_rate)
        .await?;
    decrement_stock_lines(
        &mut tx,
        branch_id,
        order_id,
        entered_by_staff_id,
        &mut stock_lines,
    )
    .await?;
    for target in &targets {
        crate::services::print_service::queue_in_tx(
            &mut tx,
            branch_id,
            Some(order_id),
            None,
            target,
            "kitchen",
        )
        .await?;
    }
    if let Some(tender) = tender {
        // DV-19: the amount is the server's total, never a
        // form value; a zero total has nothing to collect and
        // stays an ordinary pay-at-pickup order (M8).
        if tender
            .claimed_amount_yen
            .is_some_and(|claimed| claimed != total)
        {
            return Err(AppError::Conflict(PAY_NOW_MISMATCH.to_string()));
        }
        if total > 0 {
            // A payment taken now belongs to today's business
            // date; once that date is Z-closed its certified
            // figures must not move (WQ-3), so Pay now is
            // refused like a refund on a closed day.
            // The shared guard takes the branch's register
            // lock, so a Z-close cannot certify the day
            // between this check and the commit (app review H3).
            if crate::services::register_service::open_business_day_in_tx(&mut tx, branch_id)
                .await?
                .is_none()
            {
                return Err(AppError::Conflict(PAY_NOW_DAY_CLOSED.to_string()));
            }
            let (tendered, change) = match tender.method.as_str() {
                "cash" => {
                    let Some(tendered) = tender.tendered_yen else {
                        return Err(AppError::Conflict(PAY_NOW_TENDERED_MISSING.to_string()));
                    };
                    if tendered < total {
                        return Err(AppError::Conflict(format!(
                            "{PAY_NOW_SHORT_PREFIX}{tendered}:{total}"
                        )));
                    }
                    (Some(tendered), Some(tendered - total))
                }
                "card_external" => (None, Some(0)),
                _ => return Err(AppError::Conflict(PAY_NOW_METHOD.to_string())),
            };
            crate::repositories::payment_repository::insert_captured_counter_for_order(
                &mut tx,
                order_id,
                &tender.method,
                total,
                tendered,
                change,
            )
            .await?;
            crate::services::print_service::queue_in_tx(
                &mut tx,
                branch_id,
                Some(order_id),
                None,
                "counter",
                "receipt",
            )
            .await?;
            if tender.method == "cash" {
                crate::services::print_service::queue_in_tx(
                    &mut tx,
                    branch_id,
                    Some(order_id),
                    None,
                    "counter",
                    "drawer",
                )
                .await?;
            }
        }
    }
    cart_repository::clear_owner_in_tx(&mut tx, owner).await?;
    if let CartOwner::Draft(draft_id) = owner {
        cart_repository::delete_draft_in_tx(&mut tx, *draft_id).await?;
    }
    tx.commit().await?;
    Ok((order_id, pickup_number, resolved_discount))
}

/// One tracked line a placement decrements, with the names its
/// refusal shows.
struct StockLine {
    item_id: i64,
    quantity: i32,
    name: String,
    name_en: Option<String>,
}

/// W6: applies the placement's stock decrements inside
/// its transaction (workbook STOCK section 3). Lines run
/// in ascending item order — one lock order across every
/// flow, so two placements holding different carts can
/// never deadlock on item rows. The conditional update
/// IS the quantity check: a line it cannot cover refuses
/// the whole placement with the shared unavailable
/// wording, and the caller's rollback unwinds every
/// earlier decrement with the order itself. Each covered
/// line writes its 'sale' movement against the order.
async fn decrement_stock_lines(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    branch_id: i64,
    order_id: i64,
    staff_id: Option<i64>,
    stock_lines: &mut [StockLine],
) -> Result<(), AppError> {
    stock_lines.sort_by_key(|line| line.item_id);
    for line in stock_lines.iter() {
        if !stock_repository::try_decrement(tx, line.item_id, line.quantity).await? {
            return Err(AppError::Conflict(customer_item_unavailable_message(
                &line.name,
                line.name_en.as_deref(),
            )));
        }
        stock_repository::insert_movement(
            tx,
            line.item_id,
            branch_id,
            -i64::from(line.quantity),
            "sale",
            None,
            Some(order_id),
            staff_id,
        )
        .await?;
    }
    Ok(())
}

/// The branch of a phone takeout cart (DV-5): the branch
/// recorded for its key, else the default branch (carts made
/// before takeout per branch).
pub async fn takeout_cart_branch(pool: &PgPool, key: &str) -> Result<i64, AppError> {
    match cart_repository::takeout_cart_branch(pool, key).await? {
        Some(branch_id) => Ok(branch_id),
        None => branch_repository::default_branch_id(pool).await,
    }
}
