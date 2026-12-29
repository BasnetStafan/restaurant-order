//! One-time form tickets: the transport for this app's
//! Optimistic Offline Locks on staff edit forms. A port
//! of agentic-commerce's service of the same name (built
//! there 2026-11-17, commit b7200b9); the design record
//! for this project is docs/LOCKING_INVENTORY.md.
//!
//! The problem is the lost update over think-time: a form
//! is rendered from a record, the human edits for
//! minutes, and the submit writes absolute values — a
//! second tab (or a second staff member) that saved in
//! between is silently overwritten. The guard needs the
//! record's `updated_at` from render time at submit
//! time. Carrying the stamp in a hidden field exposes
//! record state to the client and lets it be edited;
//! instead each render mints a one-time random ticket,
//! and the session keeps the ticket note — scope and
//! stamp — server-side. The form carries only the
//! ticket: a forged or replayed ticket matches nothing
//! and is refused, and a ticket minted for one record
//! never validates a save for another, because the scope
//! is part of the note.
//!
//! The ticket is only the transport. The correctness
//! check is the guarded write itself: the save's UPDATE
//! carries the stamp in its WHERE (a compare-and-swap),
//! so a record that moved after the render matches zero
//! rows and the service refuses with
//! [`AppError::Conflict`].
//!
//! Tickets are capped per session (the
//! `form_ticket_limit` config value): renders that are
//! never submitted age out oldest-first, so opening edit
//! pages all afternoon cannot grow the session without
//! bound. The cap must cover a whole tables list — the
//! tables page mints one ticket per row for its inline
//! rename forms.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tower_sessions::Session;

use crate::error::AppError;

/// The session key the ticket notes live under.
const SESSION_FORM_TICKETS: &str = "form_tickets";

/// How many outstanding tickets one session keeps:
/// the `form_ticket_limit` config value (CR-29), so the
/// cap is an operator-visible setting with a name, not
/// a bare constant. The tables list mints one ticket
/// per row for its inline rename forms, so the cap must
/// cover a whole list — a shop's tables plus whatever
/// test residue the dev database carries (a 64 cap
/// silently starved rows beyond the last 64 minted;
/// their fresh tickets were refused as stale). Each
/// entry is ~100 bytes of session JSON, so a thousand
/// is still small. Beyond the cap the oldest render's
/// ticket stops validating and its submit is refused as
/// stale, which a page reload cures.
fn ticket_limit() -> usize {
    crate::config::CONFIG.form_ticket_limit
}

/// Converts a consumed ticket's bound stamp (Unix
/// microseconds) back into the timestamp the guarded
/// writes compare against. A value that cannot be a
/// timestamp at all — a corrupted ticket — reads as a
/// stale form (CR-27), never as "no guard": the
/// stamp-less path is reserved for saves that
/// legitimately carry no stamp, and letting a corrupt
/// stamp through would silently drop the guard.
pub fn expected_stamp(expected: Option<i64>) -> Result<Option<DateTime<Utc>>, AppError> {
    match expected {
        None => Ok(None),
        Some(micros) => DateTime::from_timestamp_micros(micros)
            .map(Some)
            .ok_or_else(stale_conflict),
    }
}

/// One ticket note: the record it was minted for (the
/// scope, e.g. `item:42` or `shop_profile`) and the
/// record's `updated_at` at render time, as epoch
/// microseconds.
#[derive(Clone, Serialize, Deserialize)]
struct FormTicket {
    /// The meaningless token the form carries.
    token: String,
    /// The record the ticket was minted for.
    scope: String,
    /// The record's stamp at render time.
    stamp: i64,
}

/// Mints a ticket for `scope` at `stamp`, records it in
/// the session, and returns the token for the form's
/// hidden field.
pub async fn issue(session: &Session, scope: &str, stamp: i64) -> String {
    let token = crate::session::generate_token();
    let mut tickets = load(session).await;
    tickets.push(FormTicket {
        token: token.clone(),
        scope: scope.to_string(),
        stamp,
    });
    let limit = ticket_limit();
    if tickets.len() > limit {
        let excess = tickets.len() - limit;
        tickets.drain(..excess);
    }
    if let Err(e) = session.insert(SESSION_FORM_TICKETS, tickets).await {
        // The minted token will simply never validate
        // (consume cannot find it in the stored session);
        // log so a session-store failure is visible
        // instead of surfacing as a mystery stale-form
        // refusal.
        tracing::error!("form ticket issue failed to record: {e}");
    }
    token
}

/// Spends the ticket named by `token` for `scope`:
/// removes its note and returns the recorded stamp, or
/// `None` when the session holds no such ticket (an
/// expired session, a replayed ticket, or a ticket
/// minted for another record). A matched ticket is
/// spent by its first submit, successful or not — the
/// re-rendered form carries a fresh one.
pub async fn consume(session: &Session, scope: &str, token: &str) -> Option<i64> {
    if token.is_empty() {
        return None;
    }
    let mut tickets = load(session).await;
    let position = tickets
        .iter()
        .position(|ticket| ticket.token == token && ticket.scope == scope)?;
    let ticket = tickets.remove(position);
    if let Err(e) = session.insert(SESSION_FORM_TICKETS, tickets).await {
        // The spend did not persist, so the stored
        // session still holds the ticket: honouring the
        // stamp here would leave it replayable. Fail
        // closed — the save is refused as stale and the
        // re-rendered form carries a fresh ticket.
        tracing::error!("form ticket spend failed to record: {e}");
        return None;
    }
    Some(ticket.stamp)
}

/// Carries this session's open forms over the person's own
/// side action on the same record (a photo or a stock change
/// made beside the form): every outstanding ticket of `scope`
/// taken at `before`, the stamp the action replaced, moves on to
/// `after`, the stamp it wrote. A ticket taken at any other
/// stamp is left alone, so a change somebody else saved in
/// between is still refused as stale.
pub async fn restamp(session: &Session, scope: &str, before: DateTime<Utc>, after: DateTime<Utc>) {
    let (before, after) = (before.timestamp_micros(), after.timestamp_micros());
    let mut tickets = load(session).await;
    let mut moved = false;
    for ticket in &mut tickets {
        if ticket.scope == scope && ticket.stamp == before {
            ticket.stamp = after;
            moved = true;
        }
    }
    if moved && let Err(e) = session.insert(SESSION_FORM_TICKETS, tickets).await {
        // The open form then reads as stale on its next save,
        // which refuses safely and keeps the typed text.
        tracing::error!("form ticket restamp failed to record: {e}");
    }
}

/// The session's outstanding ticket notes.
async fn load(session: &Session) -> Vec<FormTicket> {
    session
        .get(SESSION_FORM_TICKETS)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// The refusal every form-ticket guard raises when the
/// record moved after the form was rendered, in the member's
/// language; this constructor keeps the call sites one line.
pub fn stale_conflict() -> AppError {
    AppError::Conflict(crate::staff_text::current().stale_form.to_string())
}

/// The stamp for the ticket of a redrawn, refused form. After a
/// field error the form keeps the stamp it was opened with, so
/// a colleague's change in between is still noticed on the next
/// try; once the person has been told the record moved, the form
/// is taken at the current one.
pub fn redraw_stamp(expected: Option<i64>, told_stale: bool, current: DateTime<Utc>) -> i64 {
    match expected {
        Some(stamp) if !told_stale => stamp,
        _ => current.timestamp_micros(),
    }
}

/// The note under a field of a refused stale form: what is saved
/// now, when that differs from what the person typed. Line
/// breaks compare alike whichever way a browser sent them.
pub fn saved_now_note(
    field: &'static str,
    typed: &str,
    now: &str,
) -> Option<crate::validation::FieldError> {
    let now = now.replace("\r\n", "\n");
    if typed.replace("\r\n", "\n").trim() == now.trim() {
        return None;
    }
    let text = crate::staff_text::current();
    let shown = if now.trim().is_empty() {
        text.stale_blank
    } else {
        now.trim()
    };
    Some(crate::validation::FieldError::new(
        field,
        &text.fill1(text.stale_saved_now, shown),
    ))
}

/// What a guarded save should show again: the field errors of a
/// refused form, or the explanation of a save that came too late
/// (the record moved, or the ticket was spent). Both redraw the
/// form with everything the person typed. `Err` is a failure
/// that is neither.
#[allow(clippy::type_complexity)]
pub fn refused_form(
    error: AppError,
) -> Result<(Vec<crate::validation::FieldError>, Option<String>), AppError> {
    match error {
        AppError::Validation(errors) => Ok((errors, None)),
        AppError::Conflict(message) => {
            let text = crate::staff_text::current();
            let message = if message == text.stale_form {
                text.stale_form_kept.to_string()
            } else {
                message
            };
            Ok((Vec::new(), Some(message)))
        }
        other => Err(other),
    }
}
