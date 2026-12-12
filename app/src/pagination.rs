//! Pagination arithmetic shared by every surface: one
//! definition of the page-count rounding rule, so the admin
//! lists, the storefront search and the member history can
//! never drift apart on what a partial page counts as.

/// Returns how many pages `total` rows make at `per_page` rows
/// a page, rounding a partial last page up. Zero rows make zero
/// pages; a caller that must still show a pager for an empty
/// list clamps the result to at least 1.
pub fn total_pages(total: i64, per_page: i64) -> i64 {
    (total + per_page - 1) / per_page
}

/// The staff list pager: the current page clamped into
/// range, its "Page x of y" label, and prev/next hrefs
/// (built by the caller, which owns the filter parameters).
/// Shared by the orders, billing and items lists so all
/// three paginate identically (Batch 5).
#[derive(Debug, Clone)]
pub struct Pager {
    /// The current page (1-based, clamped into range).
    pub current_page: i64,
    /// Total number of pages (at least 1, even when empty).
    pub total_pages: i64,
    /// The "Page x of y" label.
    pub page_text: String,
    /// Href of the previous page, when there is one.
    pub prev_href: Option<String>,
    /// Href of the next page, when there is one.
    pub next_href: Option<String>,
}

/// Builds a Pager for `current` (1-based, clamped) over
/// `total` rows at `per_page` rows a page.
pub fn pager(current: i64, total: i64, per_page: i64, href_for: impl Fn(i64) -> String) -> Pager {
    let pages = total_pages(total, per_page).max(1);
    let page = current.clamp(1, pages);
    Pager {
        current_page: page,
        total_pages: pages,
        page_text: {
            let text = crate::staff_text::current();
            text.fill1(&text.fill1(text.items_page_text, page), pages)
        },
        prev_href: (page > 1).then(|| href_for(page - 1)),
        next_href: (page < pages).then(|| href_for(page + 1)),
    }
}

/// The (limit, offset) for a clamped 1-based page.
pub fn page_window(current: i64, total: i64, per_page: i64) -> (i64, i64) {
    let pages = total_pages(total, per_page).max(1);
    let page = current.clamp(1, pages);
    (per_page, (page - 1) * per_page)
}
