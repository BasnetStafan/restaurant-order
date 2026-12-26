//! Table access (KR-1, spec §15.4, WORKBOOK_TABLE_ACCESS): the
//! phone-right check every changing dine-in handler runs, the
//! "visit ended" note a phone keeps for the rest of the business
//! date, and the refusal answers. A table's QR stays permanent
//! and hash-only (A2); the right lives in the session layer.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use sqlx::PgPool;
use tower_sessions::Session;

use super::{TableContext, binding_token_check};
use crate::error::AppError;
use crate::models::ordering::TableSession;
use crate::models::table::DiningTable;
use crate::repositories::table_phone_repository::{self as phones, Phone, RefusedKind};
use crate::repositories::{report_repository, table_repository, table_session_repository};
use crate::session::{SESSION_ENDED_VISITS, SESSION_TABLE_PHONE_ID, SESSION_TABLE_SESSION_ID};

/// The C-04c page: "Your visit to this table has ended".
pub const VISIT_ENDED_PATH: &str = "/visit-ended";

/// The most "visit ended" notes a phone keeps (older dates are
/// dropped first; only today's matter).
const ENDED_NOTE_CAP: usize = 8;

/// What a handler is about to do, for the refusal record. A read
/// (the cart poll, the orders page) is checked but never recorded,
/// so a paid phone's open page cannot flood the staff notice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Attempt {
    /// Add to the cart, change a line, reorder.
    Add,
    /// Place an order.
    Order,
    /// Call staff, request the bill, pay at the register.
    Action,
    /// The cart poll and the orders page.
    Read,
}

impl Attempt {
    fn refused_kind(self) -> Option<RefusedKind> {
        match self {
            Self::Add => Some(RefusedKind::Add),
            Self::Order => Some(RefusedKind::Order),
            Self::Action => Some(RefusedKind::Action),
            Self::Read => None,
        }
    }
}

/// The outcome of the check.
pub enum Right {
    /// The phone holds a right to the bound, unclosed visit.
    Allowed(Box<TableContext>),
    /// The visit closed, or staff removed this phone: C-04c.
    Ended,
    /// No usable binding (never scanned, token regenerated, table
    /// inactive), or staff reset the visit's phones: scan again.
    Rescan,
}

/// The phone-right check (TA-2): the binding as before (bound
/// session, active table, current token, RP-06), then the
/// session not closed, then this phone's row of that visit, not
/// removed. A phone bound to an open visit before phone rows
/// existed gets its row now (TQ-4 (a)). Refusals are recorded
/// for every attempt but a read.
pub async fn table_right(
    pool: &PgPool,
    session: &Session,
    attempt: Attempt,
) -> Result<Right, AppError> {
    let Some(ts_id) = session
        .get::<i64>(SESSION_TABLE_SESSION_ID)
        .await
        .ok()
        .flatten()
    else {
        return Ok(Right::Rescan);
    };
    let Some(table_session) = table_session_repository::find_by_id(pool, ts_id).await? else {
        return Ok(Right::Rescan);
    };
    let Some(table) = table_repository::find_table(pool, table_session.table_id).await? else {
        return Ok(Right::Rescan);
    };
    if !table.is_active || !binding_token_check(pool, session, table.id).await? {
        return Ok(Right::Rescan);
    }
    if table_session.status == "closed" {
        note_ended_visit(pool, session, &table_session).await?;
        refuse(pool, &table_session, attempt).await;
        return Ok(Right::Ended);
    }
    let phone = match session
        .get::<i64>(SESSION_TABLE_PHONE_ID)
        .await
        .ok()
        .flatten()
    {
        None => {
            let phone = phones::join(pool, table_session.id).await?;
            let _ = session.insert(SESSION_TABLE_PHONE_ID, phone.id).await;
            phone
        }
        Some(id) => match phones::find(pool, id).await? {
            Some(phone) if phone.table_session_id == table_session.id => {
                match phone.removal.as_deref() {
                    None => phone,
                    Some("reset") => {
                        refuse(pool, &table_session, attempt).await;
                        return Ok(Right::Rescan);
                    }
                    Some(_) => {
                        refuse(pool, &table_session, attempt).await;
                        return Ok(Right::Ended);
                    }
                }
            }
            _ => {
                refuse(pool, &table_session, attempt).await;
                return Ok(Right::Ended);
            }
        },
    };
    Ok(Right::Allowed(Box::new(TableContext {
        table,
        table_session,
        phone: Some(phone),
    })))
}

/// Records the refusal of a non-read attempt against the visit.
async fn refuse(pool: &PgPool, table_session: &TableSession, attempt: Attempt) {
    if let Some(kind) = attempt.refused_kind() {
        phones::record_refused(
            pool,
            table_session.branch_id,
            table_session.table_id,
            Some(table_session.id),
            kind,
        )
        .await;
    }
}

/// The phone's stored "visit ended" notes: (table ID, business
/// date as YYYY-MM-DD).
async fn ended_notes(session: &Session) -> Vec<(i64, String)> {
    session
        .get::<Vec<(i64, String)>>(SESSION_ENDED_VISITS)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Writes "visit to this table ended, business date D" into the
/// phone's session (TA-4), D being the business date the visit
/// belongs to: the date it opened on under the branch cutoff. A
/// visit billed out today blocks the phone for the rest of today;
/// a visit the day rollover closed belongs to an earlier date and
/// blocks nothing. Written when the phone next touches its closed
/// visit, so the close itself needs no cross-session write.
pub async fn note_ended_visit(
    pool: &PgPool,
    session: &Session,
    table_session: &TableSession,
) -> Result<(), AppError> {
    let date = phones::business_date_of(pool, table_session.branch_id, table_session.opened_at)
        .await?
        .format("%Y-%m-%d")
        .to_string();
    let mut notes = ended_notes(session).await;
    if notes
        .iter()
        .any(|(table, day)| *table == table_session.table_id && *day == date)
    {
        return Ok(());
    }
    notes.push((table_session.table_id, date));
    notes.sort_by(|a, b| b.1.cmp(&a.1));
    notes.truncate(ENDED_NOTE_CAP);
    let _ = session.insert(SESSION_ENDED_VISITS, notes).await;
    Ok(())
}

/// At the QR entry: when the phone's bound visit has closed,
/// writes its "visit ended" note first (the note is written on
/// the phone's next request after the close, and the reopened link
/// may be that request).
pub async fn note_closed_binding(pool: &PgPool, session: &Session) -> Result<(), AppError> {
    let Some(ts_id) = session
        .get::<i64>(SESSION_TABLE_SESSION_ID)
        .await
        .ok()
        .flatten()
    else {
        return Ok(());
    };
    if let Some(table_session) = table_session_repository::find_by_id(pool, ts_id).await?
        && table_session.status == "closed"
    {
        note_ended_visit(pool, session, &table_session).await?;
    }
    Ok(())
}

/// Whether this phone's visit to the table ended earlier on the
/// table's current business date (TQ-1 (a)): it may then neither
/// join nor open a visit there today.
pub async fn ended_today(
    pool: &PgPool,
    session: &Session,
    table: &DiningTable,
) -> Result<bool, AppError> {
    let notes = ended_notes(session).await;
    if !notes.iter().any(|(id, _)| *id == table.id) {
        return Ok(false);
    }
    let today = report_repository::current_business_date(pool, table.branch_id)
        .await?
        .format("%Y-%m-%d")
        .to_string();
    Ok(notes
        .iter()
        .any(|(id, day)| *id == table.id && *day == today))
}

/// Whether staff removed this phone from the table's open visit:
/// it sees C-04c for that visit, even when it scans again.
pub async fn removed_from(
    pool: &PgPool,
    session: &Session,
    open: &TableSession,
) -> Result<bool, AppError> {
    let Some(id) = session
        .get::<i64>(SESSION_TABLE_PHONE_ID)
        .await
        .ok()
        .flatten()
    else {
        return Ok(false);
    };
    Ok(matches!(
        phones::find(pool, id).await?,
        Some(phone) if phone.table_session_id == open.id && phone.removal.as_deref() == Some("removed")
    ))
}

/// The phone's live row of this visit, or a new one (Phone n).
pub async fn phone_for(
    pool: &PgPool,
    session: &Session,
    table_session: &TableSession,
) -> Result<Phone, AppError> {
    if let Some(id) = session
        .get::<i64>(SESSION_TABLE_PHONE_ID)
        .await
        .ok()
        .flatten()
        && let Some(phone) = phones::find(pool, id).await?
        && phone.table_session_id == table_session.id
        && phone.removal.is_none()
    {
        return Ok(phone);
    }
    phones::join(pool, table_session.id).await
}

/// The answer once the phone's right ended: C-04c, in full (an
/// htmx request navigates there instead of swapping a page into a
/// fragment).
pub fn ended_response(hx: bool) -> Response {
    if hx {
        super::hx_navigate(VISIT_ENDED_PATH)
    } else {
        Redirect::to(VISIT_ENDED_PATH).into_response()
    }
}

/// The cart poll's answer once the right ended: htmx's
/// stop-polling status (286), nothing swapped, so the page stops
/// asking instead of reloading.
pub fn stop_polling() -> Response {
    StatusCode::from_u16(286)
        .map(IntoResponse::into_response)
        .unwrap_or_else(|_| StatusCode::NO_CONTENT.into_response())
}
