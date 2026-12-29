//! Bulk menu operations and CSV menu transfer (W5,
//! workbook docs/workbooks/WORKBOOK_MENU.md section 4).
//!
//! Bulk actions are branch-scoped and preview-first: the
//! controller plans (this module validates and computes),
//! shows the affected set, and only the confirm applies —
//! in one transaction, with one audit row written by the
//! controller. CSV import follows the EC discipline:
//! BOM/UTF-8/Shift_JIS decoding, an exact header check,
//! per-line errors, and an all-or-nothing apply.

use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::menu::{AvailabilityWindow, MenuCategory, MenuItem};
use crate::repositories::menu_repository::{self, CategoryValues, ItemValues};
use crate::validation::FieldError;

/// Data rows per import file, at most.
const MAX_IMPORT_ROWS: usize = 2000;
/// Upload size cap for the import file, in bytes.
pub const MAX_IMPORT_BYTES: usize = 2 * 1024 * 1024;

// ---------------------------------------------------------------------
// Bulk operations.

/// The bulk form (scope + operation), as posted.
#[derive(Debug, Deserialize)]
pub struct BulkForm {
    /// Scope: blank = the whole branch menu, else a
    /// category ID (its direct items only).
    #[serde(default)]
    pub scope: String,
    /// "activate", "deactivate" or "price".
    #[serde(default)]
    pub op: String,
    /// Price mode: "fixed" or "percent" (op = price).
    #[serde(default)]
    pub mode: String,
    /// The signed amount (yen or percent), as typed.
    #[serde(default)]
    pub amount: String,
    /// The confirm step's echo of the operation, so the
    /// apply re-plans exactly what was previewed.
    #[serde(default)]
    pub confirm: String,
    /// The prices the preview was computed from ([`seen_prices`]),
    /// echoed by the apply step of a price change.
    #[serde(default)]
    pub seen: String,
}

/// The prices a preview was computed from, as the apply form
/// carries them: `id:price` pairs in item-ID order.
pub fn seen_prices(mut prices: Vec<(i64, i64)>) -> String {
    prices.sort_unstable();
    prices
        .iter()
        .map(|(id, price)| format!("{id}:{price}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// A validated bulk plan: what the preview shows and the
/// apply executes.
pub struct BulkPlan {
    /// Scope category; None is the whole branch.
    pub category_id: Option<i64>,
    /// "activate", "deactivate" or "price".
    pub op: String,
    /// Price mode ("fixed"/"percent"); empty otherwise.
    pub mode: String,
    /// The signed amount; 0 for activate/deactivate.
    pub amount: i64,
    /// The scope's items: (id, name, current price).
    pub items: Vec<(i64, String, i64)>,
    /// Price updates to write: (item id, new price).
    pub updates: Vec<(i64, i64)>,
    /// How many items the price math would take below
    /// zero (the plan refuses while this is positive).
    pub negative_count: usize,
}

/// The adjusted price for one item (workbook rule):
/// percent rounds half-up to whole yen.
pub fn adjusted_price(price: i64, mode: &str, amount: i64) -> i64 {
    match mode {
        "percent" => (price * (100 + amount) + 50) / 100,
        _ => price + amount,
    }
}

/// Validates the bulk form and computes the plan.
pub async fn plan_bulk(
    pool: &PgPool,
    branch_id: i64,
    form: &BulkForm,
) -> Result<BulkPlan, AppError> {
    let mut errors = Vec::new();
    let category_id = match form.scope.trim() {
        "" => None,
        raw => match raw.parse::<i64>() {
            Ok(id)
                if menu_repository::find_category_in_branch(pool, branch_id, id)
                    .await?
                    .is_some() =>
            {
                Some(id)
            }
            _ => {
                errors.push(FieldError::new(
                    "scope",
                    crate::staff_text::current().msg_choose_an_existing_category,
                ));
                None
            }
        },
    };
    let op = match form.op.trim() {
        "activate" | "deactivate" | "price" => form.op.trim().to_string(),
        _ => {
            errors.push(FieldError::new(
                "op",
                crate::staff_text::current().msg_choose_an_operation,
            ));
            "activate".to_string()
        }
    };
    let mut mode = String::new();
    let mut amount: i64 = 0;
    if op == "price" {
        mode = match form.mode.trim() {
            "fixed" | "percent" => form.mode.trim().to_string(),
            _ => {
                errors.push(FieldError::new(
                    "mode",
                    crate::staff_text::current().msg_choose_an_adjustment_mode,
                ));
                "fixed".to_string()
            }
        };
        let typed = if mode == "percent" {
            crate::validation::percent_number(&form.amount)
        } else {
            crate::validation::whole_number(&form.amount)
        };
        // An unreadable amount gets its own message only.
        let readable = typed.is_some();
        amount = match typed {
            Some(value) => value,
            None => {
                errors.push(FieldError::new(
                    "amount",
                    crate::staff_text::current().msg_amount_must_be_a_whole,
                ));
                0
            }
        };
        if readable && amount == 0 {
            errors.push(FieldError::new(
                "amount",
                crate::staff_text::current().msg_amount_must_not_be_zero,
            ));
        }
        if mode == "percent" && !(-99..=1000).contains(&amount) {
            errors.push(FieldError::new(
                "amount",
                crate::staff_text::current().msg_percent_must_be_between_99,
            ));
        }
        if mode == "fixed" && !(-1_000_000..=1_000_000).contains(&amount) {
            errors.push(FieldError::new(
                "amount",
                crate::staff_text::current().msg_amount_must_be_between_1,
            ));
        }
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    let items = menu_repository::bulk_scope_items(pool, branch_id, category_id).await?;
    let mut updates = Vec::new();
    let mut negative_count = 0_usize;
    if op == "price" {
        for (id, _name, price) in &items {
            let new_price = adjusted_price(*price, &mode, amount);
            if new_price < 0 {
                negative_count += 1;
            } else if new_price != *price {
                updates.push((*id, new_price));
            }
        }
    }
    Ok(BulkPlan {
        category_id,
        op,
        mode,
        amount,
        items,
        updates,
        negative_count,
    })
}

/// Applies a validated plan in one transaction; returns
/// the number of rows that changed. A price change is applied
/// only to the prices its preview showed (`seen`, compared under
/// the row locks): None means a price or the scope moved since,
/// and nothing was written.
pub async fn apply_bulk(
    pool: &PgPool,
    branch_id: i64,
    plan: &BulkPlan,
    seen: &str,
    staff_id: i64,
) -> Result<Option<u64>, AppError> {
    let mut tx = pool.begin().await?;
    let changed = match plan.op.as_str() {
        "activate" | "deactivate" => {
            menu_repository::bulk_set_items_active(
                &mut tx,
                branch_id,
                plan.category_id,
                plan.op == "activate",
                staff_id,
            )
            .await?
        }
        _ => {
            let current =
                menu_repository::lock_scope_prices(&mut tx, branch_id, plan.category_id).await?;
            if seen_prices(current.clone()) != seen.trim() {
                return Ok(None);
            }
            let updates: Vec<(i64, i64)> = current
                .into_iter()
                .map(|(id, price)| (id, price, adjusted_price(price, &plan.mode, plan.amount)))
                .filter(|(_, price, new_price)| new_price != price)
                .map(|(id, _, new_price)| (id, new_price))
                .collect();
            // The preview refuses these before it offers Apply.
            if updates.iter().any(|(_, new_price)| *new_price < 0) {
                return Ok(None);
            }
            menu_repository::bulk_set_item_prices(&mut tx, &updates, staff_id).await?
        }
    };
    tx.commit().await?;
    Ok(Some(changed))
}

// ---------------------------------------------------------------------
// CSV export.

/// The items export header (workbook section 4).
pub const ITEMS_HEADER: [&str; 21] = [
    "id",
    "category_id",
    "category_name",
    "name",
    "name_en",
    "description",
    "description_en",
    "price_yen",
    "tax_class",
    "printer_target",
    "highlight",
    "is_sold_out",
    "is_active",
    "display_order",
    "available_from",
    "available_to",
    "available_weekdays",
    "available_start_time",
    "available_end_time",
    "tags",
    "allergens_checked",
];

/// The items header before the tag columns (UX-G2, UQ5-8): a
/// file with this header still imports and leaves every
/// item's tags as they are.
const ITEMS_HEADER_NO_TAGS: usize = 19;

/// The categories export header (workbook section 4).
pub const CATEGORIES_HEADER: [&str; 11] = [
    "id",
    "parent_id",
    "name",
    "name_en",
    "display_order",
    "is_active",
    "available_from",
    "available_to",
    "available_weekdays",
    "available_start_time",
    "available_end_time",
];

fn bool_text(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn date_text(value: Option<NaiveDate>) -> String {
    value.map(|d| d.to_string()).unwrap_or_default()
}

fn time_text(value: Option<NaiveTime>) -> String {
    value
        .map(|t| t.format("%H:%M").to_string())
        .unwrap_or_default()
}

fn weekdays_text(value: Option<i16>) -> String {
    match value {
        None => String::new(),
        Some(mask) => (0..7)
            .map(|bit| if mask & (1_i16 << bit) != 0 { '1' } else { '0' })
            .collect(),
    }
}

fn window_cells(window: &AvailabilityWindow) -> [String; 5] {
    [
        date_text(window.from),
        date_text(window.to),
        weekdays_text(window.weekdays),
        time_text(window.start),
        time_text(window.end),
    ]
}

/// Serializes rows with the csv crate and the EC export
/// convention: UTF-8 with a BOM.
fn to_csv(header: &[&str], rows: Vec<Vec<String>>) -> String {
    let mut writer = csv::Writer::from_writer(Vec::new());
    let _ = writer.write_record(header);
    for row in rows {
        // App review M5: names and descriptions are typed
        // text; no cell may start a spreadsheet formula.
        let _ = writer.write_record(
            row.iter()
                .map(|cell| crate::csv_cell::safe_cell(cell).into_owned()),
        );
    }
    let bytes = writer.into_inner().unwrap_or_default();
    let mut out = String::from("\u{feff}");
    out.push_str(&String::from_utf8_lossy(&bytes));
    out
}

/// The items CSV for one branch.
pub fn items_csv(items: &[MenuItem], categories: &[MenuCategory]) -> String {
    let names: std::collections::HashMap<i64, &str> =
        categories.iter().map(|c| (c.id, c.name.as_str())).collect();
    let rows = items
        .iter()
        .map(|item| {
            let mut row = vec![
                item.id.to_string(),
                item.category_id.to_string(),
                names
                    .get(&item.category_id)
                    .copied()
                    .unwrap_or_default()
                    .to_string(),
                item.name.clone(),
                item.name_en.clone().unwrap_or_default(),
                item.description.clone().unwrap_or_default(),
                item.description_en.clone().unwrap_or_default(),
                item.price_yen.to_string(),
                item.tax_class.clone(),
                item.printer_target.clone(),
                item.highlight.clone(),
                bool_text(item.is_sold_out).to_string(),
                bool_text(item.is_active).to_string(),
                item.display_order.to_string(),
            ];
            row.extend(window_cells(&item.window()));
            row.push(crate::models::menu::ordered_tags(&item.diet_tags).join(";"));
            row.push(if item.allergens_checked { "1" } else { "0" }.to_string());
            row
        })
        .collect();
    to_csv(&ITEMS_HEADER, rows)
}

/// The categories CSV for one branch.
pub fn categories_csv(categories: &[MenuCategory]) -> String {
    let rows = categories
        .iter()
        .map(|category| {
            let mut row = vec![
                category.id.to_string(),
                category
                    .parent_id
                    .map(|id| id.to_string())
                    .unwrap_or_default(),
                category.name.clone(),
                category.name_en.clone().unwrap_or_default(),
                category.display_order.to_string(),
                bool_text(category.is_active).to_string(),
            ];
            row.extend(window_cells(&category.window()));
            row
        })
        .collect();
    to_csv(&CATEGORIES_HEADER, rows)
}

// ---------------------------------------------------------------------
// CSV import.

/// One import error, pinned to its file line (the header
/// is line 1, so the first data row is line 2).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportLineError {
    /// File line number (1-based).
    pub line: usize,
    /// What is wrong with the row.
    pub message: String,
}

/// The validation report stored on the batch and shown on
/// the preview page.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportReport {
    /// Rows that would create a record.
    pub new_count: usize,
    /// Rows that would update a record.
    pub update_count: usize,
    /// Every row error found; non-empty refuses the apply.
    pub errors: Vec<ImportLineError>,
}

/// One validated item row, owned for the apply.
pub struct ItemRowData {
    /// Existing item ID; None creates.
    pub id: Option<i64>,
    /// Owning category ID (validated in-branch).
    pub category_id: i64,
    /// Item name.
    pub name: String,
    /// English name.
    pub name_en: Option<String>,
    /// Description.
    pub description: Option<String>,
    /// English description.
    pub description_en: Option<String>,
    /// Tax-inclusive price.
    pub price_yen: i64,
    /// Tax class: 'standard' or 'reduced'.
    pub tax_class: &'static str,
    /// Print routing: "kitchen" or "counter".
    pub printer_target: String,
    /// Sold-out flag.
    pub is_sold_out: bool,
    /// Active flag.
    pub is_active: bool,
    /// Highlight: "", "popular" or "recommended".
    pub highlight: String,
    /// Display order.
    pub display_order: i32,
    /// Availability window.
    pub window: AvailabilityWindow,
    /// Tags and the "allergens checked" state (UX-G2); None
    /// when the file has no tag columns (tags stay as they are).
    pub tags: Option<(Vec<String>, bool)>,
}

/// One validated category row, owned for the apply.
pub struct CategoryRowData {
    /// Existing category ID; None creates.
    pub id: Option<i64>,
    /// Parent category ID; None is top level.
    pub parent_id: Option<i64>,
    /// Category name.
    pub name: String,
    /// English name.
    pub name_en: Option<String>,
    /// Display order.
    pub display_order: i32,
    /// Active flag.
    pub is_active: bool,
    /// Availability window.
    pub window: AvailabilityWindow,
}

/// Decodes an uploaded file (the EC discipline): a UTF-8
/// BOM is stripped, strict UTF-8 is used as-is, and
/// anything else is read as Shift_JIS. None when the file is
/// not text at all (a spreadsheet, a picture): bytes neither
/// encoding knows, or control characters no CSV holds.
pub fn decode_csv(bytes: &[u8]) -> Option<String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => {
            let (text, _, unreadable) = encoding_rs::SHIFT_JIS.decode(bytes);
            if unreadable {
                return None;
            }
            text.into_owned()
        }
    };
    let binary = text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n'));
    (!binary).then_some(text)
}

/// The column the items header named `tax_rate` before
/// items registered a tax class (DV-2): a file exported
/// before then still imports, its 8 / 10 read as classes.
const ITEMS_LEGACY_TAX_COLUMN: (usize, &str) = (8, "tax_rate");

/// Parses CSV text into records, checking the header
/// exactly (order and spelling). Blank lines are skipped;
/// line numbers count file lines (header = 1).
fn parse_records(
    text: &str,
    header: &[&str],
    report: &mut ImportReport,
) -> Vec<(usize, Vec<String>)> {
    parse_records_with_legacy(text, header, None, report)
}

/// [`parse_records`], also accepting the header with one
/// legacy column name in place of the current one.
fn parse_records_with_legacy(
    text: &str,
    header: &[&str],
    legacy: Option<(usize, &str)>,
    report: &mut ImportReport,
) -> Vec<(usize, Vec<String>)> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers = reader.headers().ok().cloned();
    match headers {
        Some(found) => {
            let found: Vec<&str> = found.iter().collect();
            let legacy_match = legacy.is_some_and(|(index, name)| {
                let mut expected = header.to_vec();
                expected[index] = name;
                found == expected
            });
            if found != header && !legacy_match {
                report.errors.push(ImportLineError {
                    line: 1,
                    message: crate::staff_text::current().fill1(
                        crate::staff_text::current().msg_header_must_be_exactly,
                        header.join(","),
                    ),
                });
                return Vec::new();
            }
        }
        None => {
            report.errors.push(ImportLineError {
                line: 1,
                message: crate::staff_text::current()
                    .msg_the_file_is_empty
                    .to_string(),
            });
            return Vec::new();
        }
    }
    let mut records = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let line = index + 2;
        match record {
            Ok(record) => {
                if record.iter().all(|field| field.trim().is_empty()) {
                    continue;
                }
                records.push((
                    line,
                    record
                        .iter()
                        .map(|field| crate::csv_cell::unescape_cell(field).to_string())
                        .collect(),
                ));
            }
            Err(e) => report.errors.push(ImportLineError {
                line,
                message: crate::staff_text::current()
                    .fill1(crate::staff_text::current().msg_unreadable_row, e),
            }),
        }
    }
    if records.len() > MAX_IMPORT_ROWS {
        report.errors.push(ImportLineError {
            line: 1,
            message: crate::staff_text::current().fill1(
                crate::staff_text::current().msg_too_many_rows_at_most,
                MAX_IMPORT_ROWS,
            ),
        });
    }
    records
}

/// One row message from the catalogue, in the staff language.
fn line_text(pick: impl Fn(&crate::staff_text::StaffText) -> String) -> String {
    pick(&crate::staff_text::current())
}

fn cell(record: &[String], index: usize) -> &str {
    record.get(index).map(|s| s.trim()).unwrap_or("")
}

fn parse_bool(report: &mut ImportReport, line: usize, field: &str, raw: &str) -> bool {
    match raw {
        "true" | "1" => true,
        "false" | "0" | "" => false,
        _ => {
            report.errors.push(ImportLineError {
                line,
                message: line_text(|text| text.fill1(text.csv_bool, field)),
            });
            false
        }
    }
}

/// Parses the `tags` and `allergens_checked` cells (UX-G2,
/// UQ5-8): codes joined with `;`; an unknown code fails with
/// its line; allergens need `allergens_checked` 1 (UQ5-6).
fn parse_tags(
    report: &mut ImportReport,
    line: usize,
    raw_tags: &str,
    raw_checked: &str,
) -> (Vec<String>, bool) {
    let text = crate::staff_text::current();
    let mut codes = Vec::new();
    for code in raw_tags.split(';').map(str::trim).filter(|c| !c.is_empty()) {
        if crate::models::menu::is_diet_tag(code) {
            codes.push(code.to_string());
        } else {
            report.errors.push(ImportLineError {
                line,
                message: text.fill1(text.csv_tags_unknown, code),
            });
        }
    }
    let checked = parse_bool(report, line, "allergens_checked", raw_checked);
    let tags = crate::models::menu::ordered_tags(&codes);
    if !checked && tags.iter().any(|tag| crate::models::menu::is_allergen(tag)) {
        report.errors.push(ImportLineError {
            line,
            message: text.csv_tags_need_check.to_string(),
        });
    }
    (tags, checked)
}

fn parse_window_cells(
    report: &mut ImportReport,
    line: usize,
    from: &str,
    to: &str,
    weekdays: &str,
    start: &str,
    end: &str,
) -> AvailabilityWindow {
    let parse_date = |report: &mut ImportReport, raw: &str, label: &str| -> Option<NaiveDate> {
        if raw.is_empty() {
            return None;
        }
        match NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
            Ok(date) => Some(date),
            Err(_) => {
                report.errors.push(ImportLineError {
                    line,
                    message: line_text(|text| text.fill1(text.err_bad_date, label)),
                });
                None
            }
        }
    };
    let parse_time = |report: &mut ImportReport, raw: &str, label: &str| -> Option<NaiveTime> {
        if raw.is_empty() {
            return None;
        }
        match NaiveTime::parse_from_str(raw, "%H:%M") {
            Ok(time) => Some(time),
            Err(_) => {
                report.errors.push(ImportLineError {
                    line,
                    message: line_text(|text| text.fill1(text.err_bad_time, label)),
                });
                None
            }
        }
    };
    let from_date = parse_date(report, from, "available_from");
    let to_date = parse_date(report, to, "available_to");
    if let (Some(f), Some(t)) = (from_date, to_date)
        && f > t
    {
        report.errors.push(ImportLineError {
            line,
            message: line_text(|text| text.csv_dates_order.to_string()),
        });
    }
    let start_time = parse_time(report, start, "available_start_time");
    let end_time = parse_time(report, end, "available_end_time");
    if let (Some(s), Some(e)) = (start_time, end_time)
        && s == e
    {
        report.errors.push(ImportLineError {
            line,
            message: line_text(|text| text.csv_times_differ.to_string()),
        });
    }
    let weekdays_mask = if weekdays.is_empty() {
        None
    } else if weekdays.len() == 7 && weekdays.chars().all(|c| c == '0' || c == '1') {
        let mut mask: i16 = 0;
        for (bit, c) in weekdays.chars().enumerate() {
            if c == '1' {
                mask |= 1_i16 << bit;
            }
        }
        Some(mask)
    } else {
        report.errors.push(ImportLineError {
            line,
            message: line_text(|text| text.csv_weekdays.to_string()),
        });
        None
    };
    AvailabilityWindow {
        from: from_date,
        to: to_date,
        weekdays: weekdays_mask,
        start: start_time,
        end: end_time,
    }
}

fn required_name(report: &mut ImportReport, line: usize, raw: &str) -> String {
    let name = raw.trim().to_string();
    if name.is_empty() {
        report.errors.push(ImportLineError {
            line,
            message: line_text(|text| text.fill1(text.err_required, "name")),
        });
    } else if name.chars().count() > 100 {
        report.errors.push(ImportLineError {
            line,
            message: line_text(|text| text.fill2(text.err_too_long, "name", 100)),
        });
    }
    name
}

fn optional_text(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn parse_display_order(report: &mut ImportReport, line: usize, raw: &str) -> i32 {
    if raw.is_empty() {
        return 0;
    }
    match crate::validation::whole_number(raw).and_then(|value| i32::try_from(value).ok()) {
        Some(value) => value,
        None => {
            report.errors.push(ImportLineError {
                line,
                message: line_text(|text| text.fill1(text.err_whole_number, "display_order")),
            });
            0
        }
    }
}

/// Validates an items file against the branch's current
/// menu. The returned rows are meaningful only when the
/// report has no errors.
pub async fn validate_items(
    pool: &PgPool,
    branch_id: i64,
    text: &str,
) -> Result<(ImportReport, Vec<ItemRowData>), AppError> {
    let mut report = ImportReport::default();
    // UQ5-8: a file without the two tag columns still imports.
    let with_tags = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(text.as_bytes())
        .headers()
        .map(|found| found.len() != ITEMS_HEADER_NO_TAGS)
        .unwrap_or(true);
    let header: &[&str] = if with_tags {
        &ITEMS_HEADER
    } else {
        &ITEMS_HEADER[..ITEMS_HEADER_NO_TAGS]
    };
    let records =
        parse_records_with_legacy(text, header, Some(ITEMS_LEGACY_TAX_COLUMN), &mut report);
    let categories = menu_repository::list_categories(pool, branch_id).await?;
    let mut seen_ids = std::collections::HashSet::new();
    let mut rows = Vec::new();
    for (line, record) in &records {
        let get = |i: usize| cell(record, i);
        let id = match get(0) {
            "" => None,
            raw => match raw.parse::<i64>() {
                Ok(id) if id > 0 => {
                    if !seen_ids.insert(id) {
                        report.errors.push(ImportLineError {
                            line: *line,
                            message: crate::staff_text::current().fill1(
                                crate::staff_text::current().msg_item_id_appears_twice_in,
                                id,
                            ),
                        });
                    }
                    match menu_repository::find_item_in_branch(pool, branch_id, id).await? {
                        Some(_) => Some(id),
                        None => {
                            report.errors.push(ImportLineError {
                                line: *line,
                                message: crate::staff_text::current().fill1(
                                    crate::staff_text::current().msg_item_id_does_not_exist,
                                    id,
                                ),
                            });
                            None
                        }
                    }
                }
                _ => {
                    report.errors.push(ImportLineError {
                        line: *line,
                        message: line_text(|text| text.csv_item_id.to_string()),
                    });
                    None
                }
            },
        };
        let category_id = match get(1).parse::<i64>() {
            Ok(cid) if categories.iter().any(|c| c.id == cid) => cid,
            _ => {
                report.errors.push(ImportLineError {
                    line: *line,
                    message: line_text(|text| text.csv_category_ref.to_string()),
                });
                0
            }
        };
        let price_yen = match crate::validation::whole_number(get(7)) {
            Some(value) if value >= 0 => value,
            _ => {
                report.errors.push(ImportLineError {
                    line: *line,
                    message: line_text(|text| text.csv_price.to_string()),
                });
                0
            }
        };
        let tax_class = match crate::models::tax::parse_class(get(8)) {
            Some(class) => class,
            None => {
                report.errors.push(ImportLineError {
                    line: *line,
                    message: line_text(|text| text.csv_tax_class.to_string()),
                });
                crate::models::tax::CLASS_STANDARD
            }
        };
        let printer_target = match get(9) {
            "kitchen" => "kitchen".to_string(),
            "counter" => "counter".to_string(),
            _ => {
                report.errors.push(ImportLineError {
                    line: *line,
                    message: line_text(|text| text.csv_printer_target.to_string()),
                });
                "kitchen".to_string()
            }
        };
        let highlight = match get(10) {
            "" => String::new(),
            "popular" => "popular".to_string(),
            "recommended" => "recommended".to_string(),
            _ => {
                report.errors.push(ImportLineError {
                    line: *line,
                    message: line_text(|text| text.csv_highlight.to_string()),
                });
                String::new()
            }
        };
        let row = ItemRowData {
            id,
            category_id,
            name: required_name(&mut report, *line, get(3)),
            name_en: optional_text(get(4)),
            description: optional_text(get(5)),
            description_en: optional_text(get(6)),
            price_yen,
            tax_class,
            printer_target,
            is_sold_out: parse_bool(&mut report, *line, "is_sold_out", get(11)),
            is_active: parse_bool(&mut report, *line, "is_active", get(12)),
            highlight,
            display_order: parse_display_order(&mut report, *line, get(13)),
            window: parse_window_cells(
                &mut report,
                *line,
                get(14),
                get(15),
                get(16),
                get(17),
                get(18),
            ),
            tags: if with_tags {
                Some(parse_tags(&mut report, *line, get(19), get(20)))
            } else {
                None
            },
        };
        if row.id.is_some() {
            report.update_count += 1;
        } else {
            report.new_count += 1;
        }
        rows.push(row);
    }
    Ok((report, rows))
}

/// Validates a categories file against the branch's
/// current menu, including the W5 parent rules.
pub async fn validate_categories(
    pool: &PgPool,
    branch_id: i64,
    text: &str,
) -> Result<(ImportReport, Vec<CategoryRowData>), AppError> {
    let mut report = ImportReport::default();
    let records = parse_records(text, &CATEGORIES_HEADER, &mut report);
    let existing = menu_repository::list_categories(pool, branch_id).await?;
    let existing_by_id: std::collections::HashMap<i64, &MenuCategory> =
        existing.iter().map(|c| (c.id, c)).collect();
    let mut seen_ids = std::collections::HashSet::new();
    let mut rows = Vec::new();
    for (line, record) in &records {
        let get = |i: usize| cell(record, i);
        let id = match get(0) {
            "" => None,
            raw => match raw.parse::<i64>() {
                Ok(id) if id > 0 && existing_by_id.contains_key(&id) => {
                    if !seen_ids.insert(id) {
                        report.errors.push(ImportLineError {
                            line: *line,
                            message: crate::staff_text::current().fill1(
                                crate::staff_text::current().msg_category_id_appears_twice_in,
                                id,
                            ),
                        });
                    }
                    Some(id)
                }
                _ => {
                    report.errors.push(ImportLineError {
                        line: *line,
                        message: line_text(|text| text.csv_category_id.to_string()),
                    });
                    None
                }
            },
        };
        let parent_id = match get(1) {
            "" => None,
            raw => match raw.parse::<i64>() {
                Ok(pid) if pid > 0 => Some(pid),
                _ => {
                    report.errors.push(ImportLineError {
                        line: *line,
                        message: line_text(|text| text.csv_parent_id.to_string()),
                    });
                    None
                }
            },
        };
        let row = CategoryRowData {
            id,
            parent_id,
            name: required_name(&mut report, *line, get(2)),
            name_en: optional_text(get(3)),
            display_order: parse_display_order(&mut report, *line, get(4)),
            is_active: parse_bool(&mut report, *line, "is_active", get(5)),
            window: parse_window_cells(&mut report, *line, get(6), get(7), get(8), get(9), get(10)),
        };
        if row.id.is_some() {
            report.update_count += 1;
        } else {
            report.new_count += 1;
        }
        rows.push(row);
    }
    // Parent rules across the whole file (workbook
    // section 1): the parent must exist (in the branch or
    // as an update row of this file), must end up
    // top-level, and a category with children cannot gain
    // a parent.
    let file_parent: std::collections::HashMap<i64, Option<i64>> = rows
        .iter()
        .filter_map(|row| row.id.map(|id| (id, row.parent_id)))
        .collect();
    let final_parent = |id: i64| -> Option<Option<i64>> {
        if let Some(parent) = file_parent.get(&id) {
            Some(*parent)
        } else {
            existing_by_id.get(&id).map(|c| c.parent_id)
        }
    };
    for (index, row) in rows.iter().enumerate() {
        let line = records.get(index).map(|(line, _)| *line).unwrap_or(0);
        let Some(parent_id) = row.parent_id else {
            continue;
        };
        if row.id == Some(parent_id) {
            report.errors.push(ImportLineError {
                line,
                message: crate::staff_text::current()
                    .msg_a_category_cannot_be_its
                    .to_string(),
            });
            continue;
        }
        match final_parent(parent_id) {
            None => report.errors.push(ImportLineError {
                line,
                message: line_text(|text| text.fill1(text.csv_parent_missing, parent_id)),
            }),
            Some(Some(_)) => report.errors.push(ImportLineError {
                line,
                message: crate::staff_text::current()
                    .msg_subcategories_nest_one_level_only_2
                    .to_string(),
            }),
            Some(None) => {}
        }
        if let Some(self_id) = row.id {
            let has_children = existing
                .iter()
                .any(|c| c.parent_id == Some(self_id) && final_parent(c.id) == Some(Some(self_id)))
                || rows
                    .iter()
                    .any(|other| other.parent_id == Some(self_id) && other.id != row.id);
            if has_children {
                report.errors.push(ImportLineError {
                    line,
                    message: crate::staff_text::current()
                        .msg_this_category_has_subcategories_and
                        .to_string(),
                });
            }
        }
    }
    Ok((report, rows))
}

/// Applies validated item rows on the caller's
/// connection (the import controller wraps the apply and
/// the batch's applied stamp in one transaction).
pub async fn apply_items(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    rows: &[ItemRowData],
    staff_id: i64,
) -> Result<(), AppError> {
    for row in rows {
        // Reskin fields: the CSV carries no code /
        // barcode / cost columns, so an update row
        // preserves what the item editor stored.
        let preserved_item_fields: (Option<String>, Option<String>, Option<i64>) = match row.id {
            Some(id) => sqlx::query_as::<_, (Option<String>, Option<String>, Option<i64>)>(
                "SELECT code, barcode, cost_price_yen FROM menu_items WHERE id = $1",
            )
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?
            .unwrap_or((None, None, None)),
            None => (None, None, None),
        };
        let values = ItemValues {
            category_id: row.category_id,
            name: &row.name,
            name_en: row.name_en.as_deref(),
            description: row.description.as_deref(),
            description_en: row.description_en.as_deref(),
            price_yen: row.price_yen,
            tax_class: row.tax_class,
            printer_target: if row.printer_target == "counter" {
                "counter"
            } else {
                "kitchen"
            },
            is_sold_out: row.is_sold_out,
            is_active: row.is_active,
            display_order: row.display_order,
            highlight: match row.highlight.as_str() {
                "popular" => "popular",
                "recommended" => "recommended",
                _ => "",
            },
            window: row.window,
            // W6: the CSV carries no stock columns
            // (workbook STOCK section 6). An update row
            // preserves the item's existing threshold;
            // a new row starts without one, untracked.
            code: preserved_item_fields.0.as_deref(),
            barcode: preserved_item_fields.1.as_deref(),
            cost_price_yen: preserved_item_fields.2,
            low_stock_threshold: match row.id {
                Some(id) => sqlx::query_scalar::<_, Option<i64>>(
                    "SELECT low_stock_threshold FROM menu_items WHERE id = $1",
                )
                .bind(id)
                .fetch_optional(&mut *conn)
                .await?
                .flatten(),
                None => None,
            },
            initial_stock: None,
        };
        let id = match row.id {
            Some(id) => {
                menu_repository::update_item(conn, branch_id, id, &values, staff_id, None).await?;
                id
            }
            None => menu_repository::insert_item(conn, branch_id, &values, staff_id).await?,
        };
        if let Some((tags, checked)) = &row.tags {
            menu_repository::set_item_tags(conn, branch_id, id, tags, *checked).await?;
        }
    }
    Ok(())
}

/// Applies validated category rows on the caller's
/// connection: top-level rows first, so a child row's
/// parent always exists (and is top-level) when written.
pub async fn apply_categories(
    conn: &mut sqlx::PgConnection,
    branch_id: i64,
    rows: &[CategoryRowData],
    staff_id: i64,
) -> Result<(), AppError> {
    for pass in 0..2 {
        for row in rows {
            if (pass == 0) != row.parent_id.is_none() {
                continue;
            }
            // Reskin fields: preserved on update rows,
            // blank on creates (the CSV has no columns
            // for them).
            let (short_name, code, color_index) = match row.id {
                Some(id) => {
                    let stored = sqlx::query_as::<_, (Option<String>, Option<String>, Option<i32>)>(
                        "SELECT short_name, code, color_index FROM menu_categories WHERE id = $1",
                    )
                    .bind(id)
                    .fetch_optional(&mut *conn)
                    .await?;
                    match stored {
                        Some((short, code, color)) => (short, code, color),
                        None => (None, None, None),
                    }
                }
                None => (None, None, None),
            };
            let values = CategoryValues {
                name: &row.name,
                name_en: row.name_en.as_deref(),
                short_name: short_name.as_deref(),
                code: code.as_deref(),
                color_index,
                display_order: row.display_order,
                is_active: row.is_active,
                parent_id: row.parent_id,
                window: row.window,
            };
            match row.id {
                Some(id) => {
                    menu_repository::update_category(conn, branch_id, id, &values, staff_id, None)
                        .await?;
                }
                None => {
                    menu_repository::insert_category(conn, branch_id, &values, staff_id).await?;
                }
            }
        }
    }
    Ok(())
}
