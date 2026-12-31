//! Table access (KR-1, spec §15.4, WORKBOOK_TABLE_ACCESS): the
//! phone-right check every changing dine-in handler runs, the
//! "visit ended" note a phone keeps for the rest of the business
//! date, and the refusal answers. A table's QR is hash-only (A2)
//! and stops when a bill is paid (WORKBOOK_QR_PER_PARTY); the
//! right lives in the session layer.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use sqlx::PgPool;
use tower_sessions::Session;

use super::{TableContext, binding_token_check};
use crate::error::AppError;
use crate::messages::CUSTOMER_TABLE_QR_PAID_MESSAGE;
use crate::models::ordering::TableSession;
use crate::models::table::DiningTable;
use crate::repositories::table_phone_repository::{self as phones, Phone, RefusedKind};
use crate::repositories::{report_repository, table_repository, table_session_repository};
use crate::session::{
    SESSION_ENDED_VISITS, SESSION_OTHER_PHONE_IDS, SESSION_TABLE_PHONE_ID, SESSION_TABLE_SESSION_ID,
};

/// The C-04c page: "Your visit to this table has ended".
pub const VISIT_ENDED_PATH: &str = "/visit-ended";

/// The most "visit ended" notes, and visits at other tables, a
/// phone keeps (the oldest are dropped first; only today's
/// matter). Above any number of tables one guest sits at in a day.
const KEPT_VISITS_CAP: usize = 50;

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
    // First: a paid visit has ended whatever QR the table has now.
    if table_session.status == "closed" {
        note_ended_visit(pool, session, &table_session).await?;
        refuse(pool, &table_session, attempt).await;
        return Ok(Right::Ended);
    }
    if !table.is_active || !binding_token_check(pool, session, table.id).await? {
        return Ok(Right::Rescan);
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

/// One stored "visit ended" note: (table ID, business date as
/// YYYY-MM-DD, the ended visit's ID).
type EndedNote = (i64, String, i64);

/// The phone's stored "visit ended" notes.
async fn ended_notes(session: &Session) -> Vec<EndedNote> {
    session
        .get::<Vec<EndedNote>>(SESSION_ENDED_VISITS)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Writes "visit to this table ended, business date D" into the
/// phone's session (TA-4), D being the business date the visit was
/// billed on, also when it opened before the day start (TA-11). For
/// the rest of D the note keeps the phone out of another party's
/// visit here; an empty visit the day rollover closed belongs to
/// the date it opened on and keeps it out of nothing. Written when
/// the phone next touches its closed visit, so the close itself
/// needs no cross-session write.
pub async fn note_ended_visit(
    pool: &PgPool,
    session: &Session,
    table_session: &TableSession,
) -> Result<(), AppError> {
    let date = phones::ended_business_date(pool, table_session)
        .await?
        .format("%Y-%m-%d")
        .to_string();
    let mut notes = ended_notes(session).await;
    if notes
        .iter()
        .any(|(_, day, visit)| *visit == table_session.id && *day == date)
    {
        return Ok(());
    }
    notes.push((table_session.table_id, date, table_session.id));
    notes.sort_by(|a, b| (&b.1, b.2).cmp(&(&a.1, a.2)));
    notes.truncate(KEPT_VISITS_CAP);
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

/// The rows this phone holds: the bound one and those of visits it
/// joined at other tables before (TA-19). Scanning another table
/// does not end a visit, so each keeps counting until it closes.
async fn own_phone_ids(session: &Session) -> Vec<i64> {
    let mut ids: Vec<i64> = session
        .get(SESSION_OTHER_PHONE_IDS)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let bound: Option<i64> = session.get(SESSION_TABLE_PHONE_ID).await.ok().flatten();
    if let Some(bound) = bound {
        ids.retain(|id| *id != bound);
        ids.push(bound);
    }
    ids
}

/// Writes the "visit ended" note of every visit among these rows
/// that has closed, and returns the rows still worth keeping: those
/// of open visits, and those staff removed.
async fn note_closed_visits(
    pool: &PgPool,
    session: &Session,
    ids: &[i64],
) -> Result<Vec<i64>, AppError> {
    let rows = phones::find_many(pool, ids).await?;
    let mut keep = Vec::new();
    for id in ids {
        let Some(phone) = rows.iter().find(|phone| phone.id == *id) else {
            continue;
        };
        let Some(visit) =
            table_session_repository::find_by_id(pool, phone.table_session_id).await?
        else {
            continue;
        };
        let closed = visit.status == "closed";
        if closed {
            note_ended_visit(pool, session, &visit).await?;
        }
        if !closed || phone.removal.as_deref() == Some("removed") {
            keep.push(*id);
        }
    }
    Ok(keep)
}

/// Remembers the rows of the visits left behind when the phone is
/// bound to `entered`.
async fn keep_other_visits(session: &Session, mut ids: Vec<i64>, entered: i64) {
    ids.retain(|id| *id != entered);
    if ids.len() > KEPT_VISITS_CAP {
        ids.drain(..ids.len() - KEPT_VISITS_CAP);
    }
    let _ = session.insert(SESSION_OTHER_PHONE_IDS, ids).await;
}

/// This phone's visits to the table that ended earlier on the
/// table's current business date, latest first.
async fn ended_today(
    pool: &PgPool,
    session: &Session,
    table: &DiningTable,
) -> Result<Vec<i64>, AppError> {
    let notes = ended_notes(session).await;
    if !notes.iter().any(|(id, _, _)| *id == table.id) {
        return Ok(Vec::new());
    }
    let today = report_repository::current_business_date(pool, table.branch_id)
        .await?
        .format("%Y-%m-%d")
        .to_string();
    let mut visits: Vec<i64> = notes
        .into_iter()
        .filter(|(id, day, _)| *id == table.id && *day == today)
        .map(|(_, _, visit)| visit)
        .collect();
    visits.sort_unstable_by(|a, b| b.cmp(a));
    Ok(visits)
}

/// How the QR entry ended for one phone at one table.
pub enum Entry {
    /// The phone holds a right to the table's open visit.
    Entered {
        /// The visit it opened or joined.
        table_session: Box<TableSession>,
        /// Its row there.
        phone: Phone,
    },
    /// It was kept out (C-04c).
    Refused {
        /// The visit it was kept out of, if one is open.
        open: Option<i64>,
    },
}

/// How often the entry decides again after staff opened the visit
/// (counter entry) between its check and its own open.
const ENTRY_ATTEMPTS: usize = 3;

/// The QR entry (KR-1, TA-1 and TA-4): decides, opens or joins the
/// visit and adds the phone in one transaction, one entry per table
/// at a time, so a phone only ever joins the visit it was checked
/// against (TA-17).
///
/// A phone whose visit here was billed today may start a new visit
/// at the free table, and join one its own party started again; it
/// stays out of another party's. A phone staff removed stays out of
/// the table for the rest of the day. Everyone else enters. Scanning
/// another table in between changes none of this (TA-19, TA-20).
pub async fn enter(
    pool: &PgPool,
    session: &Session,
    table: &DiningTable,
) -> Result<Entry, AppError> {
    note_closed_binding(pool, session).await?;
    let own_ids = own_phone_ids(session).await;
    let kept = note_closed_visits(pool, session, &own_ids).await?;
    let ended = ended_today(pool, session, table).await?;

    let mut tx = pool.begin().await?;
    phones::lock_table_entry(&mut tx, table.id).await?;
    let own = phones::find_many(&mut *tx, &own_ids).await?;
    let removed_from = |visit: i64| {
        own.iter().any(|phone| {
            phone.table_session_id == visit && phone.removal.as_deref() == Some("removed")
        })
    };
    let removed_today = ended.iter().any(|visit| removed_from(*visit));

    for _ in 0..ENTRY_ATTEMPTS {
        let live = table_session_repository::find_live_by_table(&mut *tx, table.id).await?;
        // Read after the visit: a bill paid since the QR was
        // looked up has retired it by now.
        if table_repository::qr_retired(&mut tx, table.id).await? {
            return Err(AppError::Conflict(
                CUSTOMER_TABLE_QR_PAID_MESSAGE.to_string(),
            ));
        }
        if removed_today || live.as_ref().is_some_and(|open| removed_from(open.id)) {
            return Ok(Entry::Refused {
                open: live.map(|open| open.id),
            });
        }
        if let Some(open) = live {
            let held = own
                .iter()
                .find(|phone| phone.table_session_id == open.id && phone.removal.is_none());
            if let Some(phone) = held {
                let phone = phone.clone();
                tx.commit().await?;
                keep_other_visits(session, kept, phone.id).await;
                return Ok(Entry::Entered {
                    table_session: Box::new(open),
                    phone,
                });
            }
            let same_party =
                !ended.is_empty() && phones::is_same_party(&mut tx, open.id, &ended).await?;
            if same_party || !phones::close_unused_return(&mut tx, open.id).await? {
                if !same_party && !ended.is_empty() {
                    return Ok(Entry::Refused {
                        open: Some(open.id),
                    });
                }
                let phone = phones::join_on(&mut tx, open.id, ended.first().copied()).await?;
                tx.commit().await?;
                keep_other_visits(session, kept, phone.id).await;
                return Ok(Entry::Entered {
                    table_session: Box::new(open),
                    phone,
                });
            }
        }
        // The table is free. When someone else's visit opens first,
        // the phone is checked against that one.
        if table_session_repository::insert_unless_live(&mut *tx, table.id).await?
            && let Some(opened) =
                table_session_repository::find_live_by_table(&mut *tx, table.id).await?
        {
            let phone = phones::join_on(&mut tx, opened.id, ended.first().copied()).await?;
            tx.commit().await?;
            keep_other_visits(session, kept, phone.id).await;
            return Ok(Entry::Entered {
                table_session: Box::new(opened),
                phone,
            });
        }
    }
    Err(AppError::Conflict(
        "table session could not be opened".to_string(),
    ))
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
