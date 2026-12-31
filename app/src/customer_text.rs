//! Customer-surface UI strings in Japanese and English.
//!
//! Both customer fronts render Japanese by default and
//! English when the phone session's toggle says so (the
//! toggle lives on both fronts and writes the one session
//! key, so a choice on either front covers both). Templates receive
//! one resolved [`UiText`]; item names and descriptions are
//! resolved separately (name_en / description_en where
//! registered, Japanese otherwise).

impl UiText {
    /// Fills the numbered slot `{1}` of a string.
    pub fn fill1(&self, template: &str, a: impl std::fmt::Display) -> String {
        template.replacen("{1}", &a.to_string(), 1)
    }

    /// Fills the numbered slots `{1}` and `{2}` of a string,
    /// so each language puts the values in its own order.
    pub fn fill2(
        &self,
        template: &str,
        a: impl std::fmt::Display,
        b: impl std::fmt::Display,
    ) -> String {
        template
            .replacen("{1}", &a.to_string(), 1)
            .replacen("{2}", &b.to_string(), 1)
    }

    /// A payment method's label on the guest bill.
    pub fn payment_method_label(&self, method: &str) -> &'static str {
        match method {
            "komoju" => self.pay_method_online,
            "cash" => self.pay_method_cash,
            _ => self.pay_method_card,
        }
    }

    /// A payment status's label on the guest bill.
    pub fn payment_status_label(&self, status: &str) -> &'static str {
        match status {
            "captured" => self.pay_status_paid,
            "pending" => self.pay_status_pending,
            "failed" => self.pay_status_failed,
            _ => self.pay_status_cancelled,
        }
    }

    /// A tag's label by code (UX-G2); an unknown code reads as
    /// empty.
    pub fn tag_label(&self, code: &str) -> &'static str {
        match code {
            "egg" => self.tag_egg,
            "milk" => self.tag_milk,
            "wheat" => self.tag_wheat,
            "buckwheat" => self.tag_buckwheat,
            "peanut" => self.tag_peanut,
            "shrimp" => self.tag_shrimp,
            "crab" => self.tag_crab,
            "walnut" => self.tag_walnut,
            "vegetarian" => self.tag_vegetarian,
            "spicy" => self.tag_spicy,
            _ => "",
        }
    }

    /// The "+n" button's accessible name (UX-G2).
    pub fn tags_more_label(&self, count: &usize) -> String {
        self.tags_more.replacen("{}", &count.to_string(), 1)
    }

    /// A call reason's label by code (UX-G3); an unknown code
    /// reads as "Other".
    pub fn call_reason_label(&self, code: &str) -> &'static str {
        match code {
            "water" => self.call_reason_water,
            "cutlery" => self.call_reason_cutlery,
            "question" => self.call_reason_question,
            _ => self.call_reason_other,
        }
    }

    /// The four reasons in sheet order: (code, label).
    pub fn call_reasons(&self) -> [(&'static str, &'static str); 4] {
        [
            ("water", self.call_reason_water),
            ("cutlery", self.call_reason_cutlery),
            ("question", self.call_reason_question),
            ("other", self.call_reason_other),
        ]
    }

    /// The sheet's rows: (code, label, already sent on the open call).
    pub fn call_reason_rows(&self, sent: &[String]) -> Vec<(&'static str, &'static str, bool)> {
        self.call_reasons()
            .into_iter()
            .map(|(code, label)| (code, label, sent.iter().any(|s| s == code)))
            .collect()
    }

    /// The waiting line: "Staff has been called (Water · Question)".
    pub fn call_waiting_line(&self, codes: &[String]) -> String {
        if codes.is_empty() {
            return self.call_staff_waiting.to_string();
        }
        self.call_staff_waiting_reasons
            .replacen("{}", &self.call_reasons_line(codes), 1)
    }

    /// The open call's reasons as one line ("Water · Question").
    pub fn call_reasons_line(&self, codes: &[String]) -> String {
        codes
            .iter()
            .map(|code| self.call_reason_label(code))
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// The resolved strings for one render.
#[derive(Debug, Clone)]
pub struct UiText {
    /// Menu page heading.
    pub menu_title: &'static str,
    /// "Table" prefix for the bound table's label.
    pub table_prefix: &'static str,
    /// Cart link / page heading.
    pub cart: &'static str,
    /// Order history link / page heading.
    pub orders_history: &'static str,
    /// Add-to-cart button.
    pub add_to_cart: &'static str,
    /// Sold-out badge.
    pub sold_out: &'static str,
    /// Menu badge for an item outside its availability
    /// window (W5): listed, but not orderable right now.
    pub unavailable_now: &'static str,
    /// The "no choice" radio label of an optional
    /// single-select option group (W5).
    pub option_none: &'static str,
    /// Option group legend marker for a required group (W5).
    pub option_required: &'static str,
    /// Option group legend marker for an optional group (W5).
    pub option_optional: &'static str,
    /// Quantity label.
    pub quantity: &'static str,
    /// Free-text note label.
    pub note_label: &'static str,
    /// Place-order button.
    pub place_order: &'static str,
    /// Empty-cart notice.
    pub cart_empty: &'static str,
    /// Total label.
    pub total: &'static str,
    /// Back-to-menu link.
    pub back_to_menu: &'static str,
    /// Confirmation heading after placement.
    pub order_placed_title: &'static str,
    /// "Order No." label.
    pub order_number: &'static str,
    /// "Staff entry" on a round entered at the counter (C-08).
    pub round_staff_entry: &'static str,
    /// "Phone {1}" on a round (KR-1, C-08): which phone placed it.
    pub round_phone: &'static str,
    /// C-04c guidance: what to do to order again.
    pub visit_ended_guidance: &'static str,
    /// The takeout not-available page's heading (RS-02).
    pub takeout_off_title: &'static str,
    /// The takeout not-available page's guidance (RS-02).
    pub takeout_off_guidance: &'static str,
    /// C-04c heading (KR-1): the phone's visit to this table has ended.
    pub visit_ended_title: &'static str,
    /// Current orders heading (history page).
    pub current_orders: &'static str,
    /// No-orders notice.
    pub no_orders: &'static str,
    /// Remove (quantity 0) wording.
    pub remove: &'static str,
    /// Update quantity button.
    pub update: &'static str,
    /// Per-unit price suffix context: "each".
    pub each: &'static str,
    /// Bill page title.
    pub bill: &'static str,
    /// Subtotal label.
    pub subtotal: &'static str,
    /// Tax-class target label.
    pub tax_target: &'static str,
    /// "Tax included" label.
    pub tax_included: &'static str,
    /// Paid-so-far label.
    pub paid: &'static str,
    /// Remaining balance label.
    pub remaining: &'static str,
    /// The bill-request button.
    pub request_bill: &'static str,
    /// The freeze explanation under the request button.
    pub bill_freeze_note: &'static str,
    /// The pay-at-the-counter explanation (no online payment).
    pub counter_note: &'static str,
    /// The completion message on a closed bill.
    pub bill_complete: &'static str,
    /// App review M7: This bill is already in progress or finished.
    pub bill_already_started: &'static str,
    /// App review M7: There are no orders to bill yet.
    pub bill_nothing_to_bill: &'static str,
    /// App review M7: Discount ({1}%) -{2}
    pub line_discount_percent: &'static str,
    /// App review M7: Discount -{}
    pub line_discount_yen: &'static str,
    /// App review M7: Bill discount{1} -{2}
    pub bill_discount_line: &'static str,
    /// App review M7: Online payment
    pub pay_method_online: &'static str,
    /// App review M7: Cash (counter)
    pub pay_method_cash: &'static str,
    /// App review M7: Card (counter)
    pub pay_method_card: &'static str,
    /// App review M7: paid
    pub pay_status_paid: &'static str,
    /// App review M7: pending
    pub pay_status_pending: &'static str,
    /// App review M7: failed
    pub pay_status_failed: &'static str,
    /// App review M7: cancelled
    pub pay_status_cancelled: &'static str,
    /// Menu search box placeholder.
    pub search_placeholder: &'static str,
    /// Menu search: nothing matched.
    pub search_no_results: &'static str,
    /// Quick-add confirmation toast (one {} for the item name).
    pub added_to_cart: &'static str,
    /// Price suffix: the displayed price includes tax.
    pub tax_suffix: &'static str,
    /// Tax-class note for the standard rate (cards).
    pub tax_note_10: &'static str,
    /// Tax-class note for the reduced rate (cards).
    pub tax_note_8: &'static str,
    /// GUX-13: the homepage marquee play button.
    pub marquee_play: &'static str,
    /// GUX-13: the homepage marquee pause button.
    pub marquee_pause: &'static str,
    /// GUX-9: a card options button, naming the dish ({1}).
    pub options_named: &'static str,
    /// GUX-9: a card add button, naming the dish ({1}).
    pub add_named: &'static str,
    /// GUX-6 (D16): the one tax line on a menu card, 8% items.
    pub card_tax_8: &'static str,
    /// GUX-6 (D16): the one tax line on a menu card, 10% items.
    pub card_tax_10: &'static str,
    /// Recently-ordered rail heading on the menu.
    pub recent_orders_title: &'static str,
    /// Popular-items rail heading on the menu.
    pub popular_now: &'static str,
    /// Reorder button (order history / status).
    pub reorder: &'static str,
    /// Reorder done notice.
    pub reorder_notice: &'static str,
    /// Refusal/notice page title (the table-error page).
    pub notice_title: &'static str,
    /// "Approximately" marker for per-item tax figures (M15).
    pub tax_approx: &'static str,
    /// Toast close button label (U18).
    pub close_label: &'static str,
    /// Item detail modal accessible name.
    pub modal_label: &'static str,
    /// Menu empty state (U11).
    pub menu_empty: &'static str,
    /// Bill page with no orders yet (U11).
    pub bill_empty: &'static str,
    /// Landing page guidance line (QR at the table).
    pub landing_guidance: &'static str,
    /// Landing page takeout call to action.
    pub landing_takeout_cta: &'static str,
    /// Homepage hero headline when the shop profile has none
    /// (phase 4: a neutral product line, not shop copy).
    pub landing_hero_title: &'static str,
    /// Default hero title while takeout is switched off.
    pub landing_hero_title_dine_in: &'static str,
    /// Homepage hero secondary action (scrolls to signatures).
    pub landing_see_menu: &'static str,
    /// Homepage signatures section heading.
    pub landing_signatures_title: &'static str,
    /// Homepage popular section heading.
    pub landing_popular_title: &'static str,
    /// Homepage story heading when the shop profile has none.
    pub landing_story_title: &'static str,
    /// Homepage visit (shop profile) section heading.
    pub landing_visit_title: &'static str,
    /// Homepage menu-at-a-glance heading.
    pub landing_menu_title: &'static str,
    /// Hero button to the menu at a glance.
    pub landing_see_full_menu: &'static str,
    /// Menu-at-a-glance dish count; {} is the count.
    pub landing_menu_count: &'static str,
    /// Menu at a glance: a category holding one dish.
    pub landing_menu_count_one: &'static str,
    /// Closes a homepage dish list.
    pub landing_dishes_close: &'static str,
    /// Lays a sliding row out in full; {} is "13 dishes".
    pub landing_see_all: &'static str,
    /// Lays the sliding "Our menu" row out in full.
    pub landing_view_all: &'static str,
    /// Puts a laid-out row back into its sliding row.
    pub landing_show_less: &'static str,
    /// Menu-at-a-glance lowest price; {} is the price.
    pub landing_from_price: &'static str,
    /// Visit section link to the maps page.
    pub landing_map_open: &'static str,
    /// Visit section map image alt text.
    pub landing_map_alt: &'static str,
    /// Homepage title after the shop name, when no tagline is set.
    pub seo_title_default: &'static str,
    /// Homepage description when no story is set; {shop} is the
    /// shop name, {menu} the category names.
    pub seo_description_menu: &'static str,
    /// Joins the category names in that description.
    pub seo_list_separator: &'static str,
    /// Reorder partial notice (some lines unavailable).
    pub reorder_skipped: &'static str,
    /// Card button for items with options (EC's wording).
    pub choose_options: &'static str,
    /// Highlight badge: popular.
    pub popular: &'static str,
    /// Highlight badge: recommended.
    pub recommended: &'static str,
    /// Bottom cart bar: view-cart button.
    pub view_cart: &'static str,
    /// Call-staff button.
    pub call_staff: &'static str,
    /// Call-staff: a call is already open.
    pub call_staff_waiting: &'static str,
    /// UX-G2 tag: egg.
    pub tag_egg: &'static str,
    /// UX-G2 tag: milk.
    pub tag_milk: &'static str,
    /// UX-G2 tag: wheat.
    pub tag_wheat: &'static str,
    /// UX-G2 tag: buckwheat.
    pub tag_buckwheat: &'static str,
    /// UX-G2 tag: peanut.
    pub tag_peanut: &'static str,
    /// UX-G2 tag: shrimp.
    pub tag_shrimp: &'static str,
    /// UX-G2 tag: crab.
    pub tag_crab: &'static str,
    /// UX-G2 tag: walnut.
    pub tag_walnut: &'static str,
    /// UX-G2 tag: vegetarian.
    pub tag_vegetarian: &'static str,
    /// UX-G2 tag: spicy.
    pub tag_spicy: &'static str,
    /// UX-G2: the note, always shown with tags.
    pub tags_note: &'static str,
    /// UX-G2 / UQ5-6: an item whose allergens are not checked.
    pub tags_ask_staff: &'static str,
    /// UX-G2: the link that opens the legend.
    pub tags_guide_link: &'static str,
    /// UX-G2: the legend's title.
    pub tags_guide_title: &'static str,
    /// UX-G2: the chip row's accessible name.
    pub tags_chips_label: &'static str,
    /// UX-G2 / UQ5-7: an allergen chip; {} the allergen.
    pub tags_chip_no: &'static str,
    /// UX-G2: no card matches the chips and search.
    pub tags_no_match: &'static str,
    /// UX-G2: clears the chips and the search.
    pub tags_clear: &'static str,
    /// UX-G2: the "+n" button's accessible name; {} the count.
    pub tags_more: &'static str,
    /// UX-G2 / C06-A6: the item page's tag list heading.
    pub tags_heading: &'static str,
    /// UX-G2: a checked item with no allergens, on the item page.
    pub tags_none_listed: &'static str,
    /// UX-G9: the typical takeout wait; {} the minutes.
    pub wait_line: &'static str,
    /// UX-G9: the small print under the wait line.
    pub wait_note: &'static str,
    /// UX-G3: the reason sheet's title.
    pub call_sheet_title: &'static str,
    /// UX-G3: reopens the sheet while a call is open.
    pub call_sheet_more: &'static str,
    /// UX-G3: closes the reason sheet.
    pub call_sheet_cancel: &'static str,
    /// UX-G3 reason: water.
    pub call_reason_water: &'static str,
    /// UX-G3 reason: cutlery.
    pub call_reason_cutlery: &'static str,
    /// UX-G3 reason: a question.
    pub call_reason_question: &'static str,
    /// UX-G3 reason: anything else.
    pub call_reason_other: &'static str,
    /// UX-G3: marks a reason already sent on the open call.
    pub call_reason_sent: &'static str,
    /// UX-G3: the waiting line and toast; {} the reason(s).
    pub call_staff_waiting_reasons: &'static str,
    /// UX-G3: a crafted reason outside the four.
    pub call_reason_invalid: &'static str,
    /// Takeout front title (header / page titles).
    pub takeout_title: &'static str,
    /// Takeout menu: the line naming the branch a takeout
    /// code chose (DV-5).
    pub takeout_branch_prefix: &'static str,
    /// Order-status page heading / nav label.
    pub status_title: &'static str,
    /// Checkout section heading on the takeout cart page.
    pub checkout_title: &'static str,
    /// Checkout submit button.
    pub checkout_button: &'static str,
    /// UX-G8: shown under the checkout fields when name and phone were prefilled from this phone.
    pub remember_saved: &'static str,
    /// UX-G8: the control that forgets the saved name and phone.
    pub remember_clear: &'static str,
    /// Checkout name field label.
    pub name_label: &'static str,
    /// Phone field label (checkout / status lookup).
    pub phone_label: &'static str,
    /// Payment-method fieldset legend.
    pub payment_method: &'static str,
    /// Pay-at-pickup radio label.
    pub pay_at_counter_option: &'static str,
    /// Per-unit price label on cart lines.
    pub unit_price: &'static str,
    /// Pickup-number label.
    pub pickup_number: &'static str,
    /// Confirmation note under the pickup number.
    pub done_note: &'static str,
    /// Confirmation page: payment is still due, at pickup.
    pub done_pay_note: &'static str,
    /// Order again refused: the order belongs to another branch.
    pub reorder_other_branch: &'static str,
    /// Confirmation status sentence, before the link.
    pub done_status_before: &'static str,
    /// Confirmation status sentence, after the link.
    pub done_status_after: &'static str,
    /// Status lookup submit button.
    pub lookup_button: &'static str,
    /// Status page: today's orders under the same phone.
    pub todays_orders: &'static str,
    /// Takeout menu: previous-order rail heading.
    pub last_order_title: &'static str,
    /// Empty-cart link back to the menu.
    pub view_menu: &'static str,
    /// Item page sold-out notice.
    pub sold_out_note: &'static str,
    /// Cart line note prefix.
    pub note_prefix: &'static str,
    /// Status result: status row label.
    pub status_row_label: &'static str,
    /// Bill page: the pay-at-the-register button / heading.
    pub pay_at_register: &'static str,
    /// Bill page register state: staff will settle it note.
    pub register_note: &'static str,
    /// The htmx failure toast (C-03): a dropped connection
    /// or an error status on a quick-add.
    pub connection_error: &'static str,
    /// UX-X6: the bar while the connection is down.
    pub conn_reconnecting: &'static str,
    /// UX-X6: the bar while a send that failed is checked with the server.
    pub conn_checking: &'static str,
    /// Quantity stepper: decrease button label (C-12).
    pub decrease_quantity: &'static str,
    /// Quantity stepper: increase button label (C-12).
    pub increase_quantity: &'static str,
    /// Refusal page exit: back to the top page (C-07).
    pub back_to_top: &'static str,
    /// Frozen banner (UX-G1): the title when the guest asked for the bill.
    pub frozen_title_guest: &'static str,
    /// Frozen banner: the title when staff started the bill (DV-13).
    pub frozen_title_staff: &'static str,
    /// Frozen banner: the title once the session is closed.
    pub frozen_title_closed: &'static str,
    /// Frozen banner: the guidance while the bill is open at the counter.
    pub frozen_guidance: &'static str,
    /// Frozen banner: the guidance once the session is closed.
    pub frozen_closed_guidance: &'static str,
    /// Frozen banner: the link to the bill page.
    pub view_bill: &'static str,
    /// Bill hand-off card (UX-G6): the lead line.
    pub handoff_lead: &'static str,
    /// Bill hand-off card: the amount label.
    pub handoff_amount_label: &'static str,
    /// Takeout ready card (UX-G7): the guidance line.
    pub ready_guidance: &'static str,
    /// Shared-cart refresh (UX-G5): the toast when another phone changed the cart.
    pub cart_updated: &'static str,
    /// Review sheet (UX-G4): the title for one item.
    pub review_title_one: &'static str,
    /// Review sheet: the title for several items ({} = the total quantity).
    pub review_title_many: &'static str,
    /// Review sheet: the note under the total.
    pub review_note: &'static str,
    /// Review sheet: the safe button.
    pub review_back: &'static str,
    /// Review sheet: the send button.
    pub review_send: &'static str,
    /// The skip link to the main content (UX-X1).
    pub skip_to_content: &'static str,
    /// The bottom navigation's accessible name (UX-X1).
    pub main_navigation: &'static str,
    /// The breadcrumb trail's accessible name (UX-X1).
    pub breadcrumb_label: &'static str,
    /// An add cut short by the limit; the slot is how many went in.
    pub added_up_to_limit: &'static str,
    /// An add to a line that already holds the limit.
    pub cart_line_full: &'static str,
    /// After Order again: some dishes stopped at the limit.
    pub reorder_limit_note: &'static str,
    /// After Order again: added, except the dishes in the slot.
    pub reorder_left_out: &'static str,
    /// After Order again: nothing went in; the slot names the
    /// dishes.
    pub reorder_none: &'static str,
    /// Between dish names in a sentence.
    pub name_separator: &'static str,
    /// A quantity change made from a number another phone had
    /// already moved; the slot is the quantity kept.
    pub cart_line_moved: &'static str,
    /// The same, when the line is no longer in the cart.
    pub cart_line_gone: &'static str,
    /// Under a cart line that cannot be ordered right now.
    pub cart_line_unavailable: &'static str,
    /// The bill page and banner of a voided bill (CF-D7).
    pub bill_voided_title: &'static str,
    /// What to do about a voided bill.
    pub bill_voided_guidance: &'static str,
    /// The heading of the page that asks for a new scan.
    pub scan_again_title: &'static str,
}

/// Resolves the string set for the session language.
pub fn texts(en: bool) -> UiText {
    if en {
        UiText {
            menu_title: "Menu",
            table_prefix: "Table",
            cart: "Cart",
            orders_history: "Orders",
            add_to_cart: "Add to cart",
            sold_out: "Sold out",
            unavailable_now: "Not available now",
            option_none: "None",
            option_required: "Required",
            option_optional: "Optional",
            quantity: "Quantity",
            note_label: "Note (allergies, etc.)",
            place_order: "Place order",
            cart_empty: "Your cart is empty.",
            total: "Total",
            back_to_menu: "Back to menu",
            order_placed_title: "Order received",
            order_number: "Order No.",
            round_staff_entry: "Staff entry",
            round_phone: "Phone {1}",
            visit_ended_guidance: "To order again, please ask our staff for a new QR code.",
            takeout_off_title: "Takeout is not available",
            takeout_off_guidance: "We are not taking takeout orders at the moment. To eat in, please scan the QR code at your table.",
            visit_ended_title: "Your visit to this table has ended. Thank you!",
            current_orders: "Your orders",
            no_orders: "No orders yet.",
            remove: "Remove",
            update: "Update",
            each: "each",
            bill: "Bill",
            subtotal: "Subtotal",
            tax_target: " items",
            tax_included: "incl. tax",
            paid: "Paid",
            remaining: "Remaining",
            request_bill: "Request the bill",
            bill_freeze_note: "Once you request the bill, no more items can be added. Our staff can reopen it if you need anything else.",
            counter_note: "Please pay at the counter.",
            bill_complete: "Thank you — your bill is fully paid.",
            bill_already_started: "This bill is already in progress or finished.",
            bill_nothing_to_bill: "There are no orders to bill yet.",
            line_discount_percent: "Discount ({1}%) -{2}",
            line_discount_yen: "Discount -{}",
            bill_discount_line: "Bill discount{1} -{2}",
            pay_method_online: "Online payment",
            pay_method_cash: "Cash (counter)",
            pay_method_card: "Card (counter)",
            pay_status_paid: "paid",
            pay_status_pending: "pending",
            pay_status_failed: "failed",
            pay_status_cancelled: "cancelled",
            search_placeholder: "Search the menu",
            search_no_results: "No dishes match your search.",
            added_to_cart: "{} added to your cart",
            tax_suffix: "(incl. tax)",
            tax_note_10: "Tax included, 10% standard rate",
            tax_note_8: "Tax included, 8% reduced rate",
            marquee_play: "Play the moving text",
            marquee_pause: "Pause the moving text",
            options_named: "Choose options for {1}",
            add_named: "Add {1} to cart",
            card_tax_8: "(tax incl., 8% reduced)",
            card_tax_10: "(tax incl., 10%)",
            recent_orders_title: "Recently ordered",
            popular_now: "Popular now",
            reorder: "Order again",
            reorder_notice: "The order was added to your cart.",
            notice_title: "Notice",
            tax_approx: "approx. ",
            close_label: "Close",
            modal_label: "Item details",
            menu_empty: "No menu items are available right now.",
            bill_empty: "No orders yet. When you place an order it will appear here.",
            landing_guidance: "To order in the restaurant, please scan the QR code at your table.",
            landing_takeout_cta: "Order takeout here",
            landing_hero_title: "Order at your table or for takeout",
            landing_hero_title_dine_in: "Order right from your table",
            landing_see_menu: "See our signatures",
            landing_signatures_title: "Signatures",
            landing_popular_title: "Popular",
            landing_story_title: "Our story",
            landing_visit_title: "Visit",
            landing_menu_title: "Our menu",
            landing_see_full_menu: "See the menu",
            landing_menu_count: "{} dishes",
            landing_menu_count_one: "1 dish",
            landing_dishes_close: "Close",
            landing_see_all: "View all {}",
            landing_view_all: "View all",
            landing_show_less: "Show less",
            landing_from_price: "from {}",
            landing_map_open: "Open in maps",
            landing_map_alt: "Map to the shop",
            seo_title_default: "Restaurant menu and prices",
            seo_description_menu: "See the menu at {shop}, with photos and tax-included prices: {menu}.",
            seo_list_separator: ", ",
            reorder_skipped: "Some items are not available right now.",
            choose_options: "Choose options",
            popular: "Popular",
            recommended: "Recommended",
            view_cart: "View cart",
            call_staff: "Call staff",
            call_staff_waiting: "Staff has been called",
            tag_egg: "Egg",
            tag_milk: "Milk",
            tag_wheat: "Wheat",
            tag_buckwheat: "Buckwheat",
            tag_peanut: "Peanut",
            tag_shrimp: "Shrimp",
            tag_crab: "Crab",
            tag_walnut: "Walnut",
            tag_vegetarian: "Vegetarian",
            tag_spicy: "Spicy",
            tags_note: "Allergen information is a guide. Please confirm with staff.",
            tags_ask_staff: "Allergens: ask staff",
            tags_guide_link: "Allergen guide",
            tags_guide_title: "Allergen and dietary icons",
            tags_chips_label: "Filter the menu",
            tags_chip_no: "No {}",
            tags_no_match: "No items match these filters.",
            tags_clear: "Clear filters",
            tags_more: "{} more: open the allergen guide",
            tags_heading: "Allergens and dietary",
            tags_none_listed: "None of the 8 listed allergens",
            wait_line: "Usually ready in about {} min",
            wait_note: "This is a guide based on recent orders.",
            call_sheet_title: "What do you need?",
            call_sheet_more: "Need something else?",
            call_sheet_cancel: "Cancel",
            call_reason_water: "Water",
            call_reason_cutlery: "Cutlery",
            call_reason_question: "Question",
            call_reason_other: "Other",
            call_reason_sent: "Sent",
            call_staff_waiting_reasons: "Staff has been called ({})",
            call_reason_invalid: "Please choose one of the listed requests.",
            takeout_title: "Takeout",
            takeout_branch_prefix: "Ordering from:",
            status_title: "Order status",
            checkout_title: "Checkout",
            checkout_button: "Place order",
            remember_saved: "Saved on this phone",
            remember_clear: "Clear",
            name_label: "Name",
            phone_label: "Phone number",
            payment_method: "Payment method",
            pay_at_counter_option: "Pay at the counter (cash or card)",
            unit_price: "Unit price",
            pickup_number: "Pickup No.",
            done_note: "When your order is ready, we'll call this number. Please give the number when you pick up your order.",
            done_pay_note: "Please pay at the counter when you pick up your order, by cash or card.",
            reorder_other_branch: "That order was placed at another branch, so it can't be added to this cart.",
            done_status_before: "You can check the progress on the ",
            done_status_after: " page with your pickup number and phone number.",
            lookup_button: "Check status",
            todays_orders: "Today's orders (same phone number)",
            last_order_title: "Your last order",
            view_menu: "View the menu",
            sold_out_note: "Sold out - this item can't be ordered right now.",
            note_prefix: "Note: ",
            status_row_label: "Status",
            pay_at_register: "Pay at the register",
            register_note: "Our staff will settle your bill at the register.",
            connection_error: "Connection failed. Please wait a moment and try again.",
            conn_reconnecting: "Reconnecting…",
            conn_checking: "Checking whether that went through…",
            decrease_quantity: "Decrease quantity",
            increase_quantity: "Increase quantity",
            back_to_top: "Back to top",
            frozen_title_guest: "You've asked for the bill",
            frozen_title_staff: "Your bill is being prepared",
            frozen_title_closed: "Your bill is complete",
            frozen_guidance: "Please ask staff if you'd like to add more.",
            frozen_closed_guidance: "Thank you. To order again, please ask our staff for a new QR code.",
            view_bill: "View bill",
            handoff_lead: "Show this screen to the cashier",
            handoff_amount_label: "Amount to pay",
            ready_guidance: "Please show this pickup number at the counter.",
            cart_updated: "Your table updated the cart",
            review_title_one: "Send 1 item to the kitchen?",
            review_title_many: "Send {} items to the kitchen?",
            review_note: "Once sent, the order can't be changed from this phone.",
            review_back: "Back to cart",
            review_send: "Send order",
            skip_to_content: "Skip to content",
            main_navigation: "Main navigation",
            breadcrumb_label: "Breadcrumb",
            added_up_to_limit: "You can have up to 20 of the same dish, so we added {} more.",
            cart_line_full: "Not added: your cart already has 20 of this dish, which is the most you can order at once.",
            reorder_limit_note: "You can have up to 20 of the same dish in the cart.",
            reorder_left_out: "Added to your cart, except these, which can't be ordered right now: {}",
            reorder_none: "Nothing was added to your cart. These can't be ordered right now: {}",
            name_separator: ", ",
            cart_line_moved: "Someone at your table had already changed this to {}, so your change was not made.",
            cart_line_gone: "That dish is no longer in the cart. Someone at your table removed it or sent the order.",
            cart_line_unavailable: "Not available right now. Remove it, or lower the quantity, to send your order.",
            bill_voided_title: "This bill was cancelled",
            bill_voided_guidance: "Please ask our staff if you have any questions.",
            scan_again_title: "Please scan the QR code again",
        }
    } else {
        UiText {
            menu_title: "メニュー",
            table_prefix: "テーブル",
            cart: "カート",
            orders_history: "注文履歴",
            add_to_cart: "カートに入れる",
            sold_out: "売り切れ",
            unavailable_now: "時間外",
            option_none: "指定なし",
            option_required: "必須",
            option_optional: "任意",
            quantity: "数量",
            note_label: "備考（アレルギーなど）",
            place_order: "注文する",
            cart_empty: "カートは空です。",
            total: "合計",
            back_to_menu: "メニューに戻る",
            order_placed_title: "ご注文を受け付けました",
            order_number: "注文番号",
            round_staff_entry: "スタッフ入力",
            round_phone: "スマホ {1}",
            visit_ended_guidance: "追加のご注文は、スタッフに新しいQRコードをお申し付けください。",
            takeout_off_title: "テイクアウトは現在ご利用いただけません",
            takeout_off_guidance: "ただいまテイクアウトのご注文は承っておりません。店内でのご注文は、お席のQRコードからお願いします。",
            visit_ended_title: "このテーブルでのご利用は終了しました。ありがとうございました。",
            current_orders: "現在のご注文",
            no_orders: "まだ注文がありません。",
            remove: "削除",
            update: "変更",
            each: "1個",
            bill: "お会計",
            subtotal: "小計",
            tax_target: "対象",
            tax_included: "内消費税",
            paid: "お支払い済み",
            remaining: "残額",
            request_bill: "お会計をお願いする",
            bill_freeze_note: "お会計をお願いすると、新しいご注文はできなくなります。追加のご注文がある場合はスタッフにお声がけください。",
            counter_note: "レジにてお支払いください。",
            bill_complete: "お会計が完了しました。ありがとうございました。",
            bill_already_started: "このお会計はすでに進行中か、終了しています。",
            bill_nothing_to_bill: "お会計できる注文がありません。",
            line_discount_percent: "割引({1}%) −{2}",
            line_discount_yen: "値引き −{}",
            bill_discount_line: "お会計値引き{1} −{2}",
            pay_method_online: "オンライン決済",
            pay_method_cash: "現金（レジ）",
            pay_method_card: "カード（レジ）",
            pay_status_paid: "支払済",
            pay_status_pending: "処理中",
            pay_status_failed: "失敗",
            pay_status_cancelled: "取消",
            search_placeholder: "メニュー名で検索",
            search_no_results: "一致するメニューはありません",
            added_to_cart: "{}をカートに追加しました",
            tax_suffix: "(税込)",
            tax_note_10: "税込・標準税率10%",
            tax_note_8: "税込・軽減税率8%",
            marquee_play: "流れる文字を動かす",
            marquee_pause: "流れる文字を止める",
            options_named: "{1}のオプションを選ぶ",
            add_named: "{1}をカートに入れる",
            card_tax_8: "（税込・軽減8%）",
            card_tax_10: "（税込・10%）",
            recent_orders_title: "最近の注文",
            popular_now: "人気メニュー",
            reorder: "もう一度注文する",
            reorder_notice: "ご注文の内容をカートに追加しました。",
            notice_title: "ご案内",
            tax_approx: "約",
            close_label: "閉じる",
            modal_label: "商品詳細",
            menu_empty: "ただいま表示できるメニューがありません。",
            bill_empty: "まだ注文がありません。注文するとここに表示されます。",
            landing_guidance: "店内でのご注文は、お席のQRコードからお願いします。",
            landing_takeout_cta: "テイクアウトのご注文はこちら",
            landing_hero_title: "テーブルでもテイクアウトでも、ここからご注文",
            landing_hero_title_dine_in: "ご注文はお席から、どうぞ",
            landing_see_menu: "看板料理を見る",
            landing_signatures_title: "看板料理",
            landing_popular_title: "人気メニュー",
            landing_story_title: "私たちの物語",
            landing_visit_title: "店舗情報",
            landing_menu_title: "メニュー",
            landing_see_full_menu: "メニューを見る",
            landing_menu_count: "{}品",
            landing_menu_count_one: "1品",
            landing_dishes_close: "閉じる",
            landing_see_all: "{}をすべて表示",
            landing_view_all: "すべて表示",
            landing_show_less: "折りたたむ",
            landing_from_price: "{}〜",
            landing_map_open: "地図で開く",
            landing_map_alt: "お店までの地図",
            seo_title_default: "レストランのメニューと料金",
            seo_description_menu: "{shop}のメニューを写真と税込価格でご紹介します。{menu}。",
            seo_list_separator: "、",
            reorder_skipped: "一部は現在ご注文いただけませんでした。",
            choose_options: "選択する",
            popular: "人気",
            recommended: "おすすめ",
            view_cart: "カートを見る",
            call_staff: "店員を呼ぶ",
            call_staff_waiting: "呼び出し中",
            tag_egg: "卵",
            tag_milk: "乳",
            tag_wheat: "小麦",
            tag_buckwheat: "そば",
            tag_peanut: "落花生",
            tag_shrimp: "えび",
            tag_crab: "かに",
            tag_walnut: "くるみ",
            tag_vegetarian: "ベジタリアン",
            tag_spicy: "辛い",
            tags_note: "アレルギー情報は目安です。必ずスタッフにご確認ください。",
            tags_ask_staff: "アレルギー：スタッフにお尋ねください",
            tags_guide_link: "アレルギー表示について",
            tags_guide_title: "アレルギー・食事の配慮の表示",
            tags_chips_label: "メニューの絞り込み",
            tags_chip_no: "{}なし",
            tags_no_match: "条件に合う商品はありません。",
            tags_clear: "条件をクリア",
            tags_more: "ほか{}件：アレルギー表示を開く",
            tags_heading: "アレルギー・食事の配慮",
            tags_none_listed: "特定原材料8品目は含まれていません",
            wait_line: "通常 約{}分でご用意できます",
            wait_note: "最近のご注文からの目安です。",
            call_sheet_title: "ご用件をお選びください",
            call_sheet_more: "ほかのご用件",
            call_sheet_cancel: "キャンセル",
            call_reason_water: "お水",
            call_reason_cutlery: "カトラリー",
            call_reason_question: "質問",
            call_reason_other: "その他",
            call_reason_sent: "送信済み",
            call_staff_waiting_reasons: "スタッフを呼び出しました（{}）",
            call_reason_invalid: "表示されている項目からお選びください。",
            takeout_title: "テイクアウト",
            takeout_branch_prefix: "ご注文の店舗：",
            status_title: "注文状況",
            checkout_title: "ご注文手続き",
            checkout_button: "注文を確定する",
            remember_saved: "この端末に保存しています",
            remember_clear: "消去",
            name_label: "お名前",
            phone_label: "電話番号",
            payment_method: "お支払い方法",
            pay_at_counter_option: "店頭でお支払い（現金・カード）",
            unit_price: "単価",
            pickup_number: "受付番号",
            done_note: "出来上がりましたら、この番号でお呼びします。お受け取りの際に番号をお伝えください。",
            done_pay_note: "お支払いは、お受け取りの際に店頭でお願いいたします（現金・カード）。",
            reorder_other_branch: "ほかの店舗でのご注文のため、このカートには追加できません。",
            done_status_before: "進行状況は",
            done_status_after: "から、受付番号と電話番号で確認できます。",
            lookup_button: "確認する",
            todays_orders: "本日のご注文（同じ電話番号）",
            last_order_title: "前回の注文",
            view_menu: "メニューを見る",
            sold_out_note: "売り切れのため、現在ご注文いただけません。",
            note_prefix: "備考: ",
            status_row_label: "状況",
            pay_at_register: "レジで支払う",
            register_note: "スタッフがレジでお会計を承ります。",
            connection_error: "通信に失敗しました。時間をおいて再度お試しください。",
            conn_reconnecting: "再接続しています…",
            conn_checking: "送信できたか確認しています…",
            decrease_quantity: "数量を減らす",
            increase_quantity: "数量を増やす",
            back_to_top: "トップに戻る",
            frozen_title_guest: "お会計をご依頼いただきました",
            frozen_title_staff: "お会計の準備を進めています",
            frozen_title_closed: "お会計が完了しました",
            frozen_guidance: "追加のご注文はスタッフにお声がけください。",
            frozen_closed_guidance: "ありがとうございました。追加のご注文は、スタッフに新しいQRコードをお申し付けください。",
            view_bill: "お会計を見る",
            handoff_lead: "この画面をレジでお見せください",
            handoff_amount_label: "お支払い金額",
            ready_guidance: "カウンターでこの受け取り番号をお見せください。",
            cart_updated: "同じテーブルの方がカートを更新しました",
            review_title_one: "1点を注文しますか？",
            review_title_many: "{}点を注文しますか？",
            review_note: "送信後は、このスマホから注文を変更できません。",
            review_back: "カートに戻る",
            review_send: "注文を送信する",
            skip_to_content: "メインコンテンツへ移動",
            main_navigation: "メインナビゲーション",
            breadcrumb_label: "現在の位置",
            added_up_to_limit: "同じ商品は20点までのため、{}点だけ追加しました。",
            cart_line_full: "追加できませんでした。この商品は、一度にご注文いただける上限の20点がすでにカートに入っています。",
            reorder_limit_note: "同じ商品は、カートに20点まで入れられます。",
            reorder_left_out: "カートに追加しました。ただし、次の商品は現在ご注文いただけません：{}",
            reorder_none: "カートに追加できませんでした。次の商品は現在ご注文いただけません：{}",
            name_separator: "、",
            cart_line_moved: "同じテーブルの方が先に数量を{}に変更したため、今回の変更は反映していません。",
            cart_line_gone: "この商品はカートにありません。同じテーブルの方が削除したか、すでに注文を送信しています。",
            cart_line_unavailable: "現在ご注文いただけません。削除するか、数量を減らしてから送信してください。",
            bill_voided_title: "このお会計は取り消されました",
            bill_voided_guidance: "ご不明な点は、スタッフにお尋ねください。",
            scan_again_title: "QRコードをもう一度読み取ってください",
        }
    }
}

/// The one tax line beside a menu card's price (GUX-6, D16):
/// "tax included" with the rate for 8 and 10; any other rate
/// keeps the plain "(incl. tax)" suffix, never a guessed
/// class (C-13).
pub fn card_tax(rate: i32, t: &UiText) -> &'static str {
    match rate {
        8 => t.card_tax_8,
        10 => t.card_tax_10,
        _ => t.tax_suffix,
    }
}

/// The tax-class note for an item's rate (C-13): the
/// class is named only for the rates the shop actually
/// uses - 8 is the reduced rate, 10 the standard rate.
/// Any other rate gets NO class note rather than a
/// guessed one, so a future third class (a 0% / non-taxable
/// item, say) can never be silently mislabelled as the
/// standard rate. The included-tax amount beside the note
/// is computed from the rate itself and stays correct.
pub fn tax_note(rate: i32, t: &UiText) -> String {
    match rate {
        8 => t.tax_note_8.to_string(),
        10 => t.tax_note_10.to_string(),
        _ => String::new(),
    }
}

/// The status label in the session language.
pub fn status_label(status: &str, en: bool) -> &'static str {
    match (status, en) {
        ("placed", true) => "Received",
        ("placed", false) => "注文受付",
        ("cooking", true) => "Cooking",
        ("cooking", false) => "調理中",
        ("served", true) => "Served",
        ("served", false) => "提供済み",
        ("ready", true) => "Ready for pickup",
        ("ready", false) => "できあがりました",
        ("picked_up", true) => "Picked up",
        ("picked_up", false) => "受取済み",
        ("cancelled", true) => "Cancelled",
        ("cancelled", false) => "キャンセル",
        // A voided order reads as cancelled to the guest (DV-7).
        ("voided", true) => "Cancelled",
        ("voided", false) => "キャンセル",
        ("awaiting_payment", true) => "Awaiting payment",
        ("awaiting_payment", false) => "お支払い待ち",
        _ => "—",
    }
}

/// The status label on a table's own pages. Staff are too busy at
/// the tables to keep Received / Cooking / Served current, so a
/// seated guest is not shown them (owner decision, 2026-12-29);
/// the staff screens keep every status. Only an order that is no
/// longer charged says so: cancelled, or voided.
pub fn dine_in_status_label(status: &str, en: bool) -> Option<&'static str> {
    match status {
        "cancelled" | "voided" => Some(status_label(status, en)),
        _ => None,
    }
}

/// Picks the display name: the English one in English mode
/// when registered, the registered (Japanese) one otherwise.
pub fn display_name<'a>(name: &'a str, name_en: &'a Option<String>, en: bool) -> &'a str {
    if en
        && let Some(en_name) = name_en.as_deref()
        && !en_name.is_empty()
    {
        return en_name;
    }
    name
}

/// Picks the display description, same rule as the name.
pub fn display_description<'a>(
    description: &'a Option<String>,
    description_en: &'a Option<String>,
    en: bool,
) -> &'a str {
    if en
        && let Some(en_desc) = description_en.as_deref()
        && !en_desc.is_empty()
    {
        return en_desc;
    }
    description.as_deref().unwrap_or("")
}

/// Puts a messages.rs customer string into the guest's
/// language. The service layer speaks the Japanese constants;
/// the customer fronts (takeout, dine-in, the table-error
/// page) map the known ones here so an English session
/// never sees Japanese error text. A refusal that names a dish
/// or an option group carries both of its names, so it is
/// restated here in either language. Unknown strings pass
/// through unchanged.
pub fn localize_message(message: &str, en: bool) -> String {
    use crate::messages::*;
    if let Some(names) = parse_item_unavailable_message(message) {
        let name = pick_name(names, en);
        return if en {
            format!("Sorry, \u{201c}{name}\u{201d} is not available right now.")
        } else {
            format!("申し訳ありません。「{name}」は現在ご注文いただけません。")
        };
    }
    if let Some(names) = parse_option_missing_message(message) {
        let name = pick_name(names, en);
        return if en {
            format!("Please choose an option for \u{201c}{name}\u{201d}.")
        } else {
            format!("「{name}」を選択してください。")
        };
    }
    // The W5 option-limit refusals compose the group name
    // with a bound: parse them back and restate them.
    if let Some((names, bound, kind)) = parse_option_limit_message(message) {
        let name = pick_name(names, en);
        return match (kind, en) {
            (OptionLimitKind::Min, true) => {
                format!("Please choose at least {bound} options for \u{201c}{name}\u{201d}.")
            }
            (OptionLimitKind::Max, true) => {
                format!("Please choose no more than {bound} options for \u{201c}{name}\u{201d}.")
            }
            (OptionLimitKind::Min, false) => customer_option_min_message(name, None, bound),
            (OptionLimitKind::Max, false) => customer_option_max_message(name, None, bound),
        };
    }
    if !en {
        return message.to_string();
    }
    let exact = match message {
        CUSTOMER_NAME_REQUIRED_MESSAGE => "Please enter your name.",
        CUSTOMER_PHONE_INVALID_MESSAGE => {
            "Please enter a phone number of 10 or 11 digits that starts with 0 (e.g. 090-1234-5678)."
        }
        CUSTOMER_TAKEOUT_RATE_LIMITED_MESSAGE => {
            "Many orders have come from this phone recently. Please try again a little later, or contact the shop."
        }
        CUSTOMER_STATUS_NOT_FOUND_MESSAGE => {
            "No order found. Please check your pickup number and phone number."
        }
        CUSTOMER_CART_EMPTY_MESSAGE => "Your cart is empty.",
        CUSTOMER_OPTION_REQUIRED_MESSAGE => "Please choose an option.",
        CUSTOMER_QUANTITY_RANGE_MESSAGE => "Quantity must be between 1 and 20.",
        CUSTOMER_NOTE_TOO_LONG_MESSAGE => "Please keep the note within 200 characters.",
        CUSTOMER_STATUS_THROTTLED_MESSAGE => {
            "Too many lookup attempts. Please wait a while and try again."
        }
        CUSTOMER_ITEM_UNAVAILABLE_MESSAGE => "Sorry, this item is not available right now.",
        CUSTOMER_BRANCH_UNAVAILABLE_MESSAGE => {
            "Sorry, this branch is not taking takeout orders right now."
        }
        CUSTOMER_PAGE_NOT_FOUND_MESSAGE => "That page could not be found.",
        CUSTOMER_REQUEST_UNREADABLE_MESSAGE => {
            "We couldn't read that request. Please check your entries and try again."
        }
        CUSTOMER_SERVER_ERROR_MESSAGE => "Something went wrong. Please try again in a moment.",
        CUSTOMER_TABLE_NOT_FOUND_MESSAGE => {
            "This QR code is invalid. Please ask a member of staff for help."
        }
        CUSTOMER_TABLE_QR_PAID_MESSAGE => {
            "The bill for this QR code has been paid, so it no longer works. Please ask our staff for a new one."
        }
        CUSTOMER_TABLE_INACTIVE_MESSAGE => {
            "This table is not available right now. Please ask a member of staff for help."
        }
        CUSTOMER_NO_TABLE_SESSION_MESSAGE => {
            "We couldn't confirm your table. Please scan the QR code on your table again."
        }
        CUSTOMER_SESSION_FROZEN_MESSAGE => {
            "The bill is being processed, so new orders can't be added."
        }
        CUSTOMER_VISIT_ENDED_MESSAGE => "Your visit to this table has ended. Thank you!",
        CUSTOMER_CART_CHANGED_MESSAGE => {
            "Your table changed the cart. Please check it and send again."
        }
        CUSTOMER_TOTAL_CHANGED_MESSAGE => {
            "The total has changed, so your order was not sent. Please check the new total and send it again."
        }
        CUSTOMER_CONFIRM_TOTAL_MESSAGE => {
            "Your order has not been sent yet. Please check the dishes and the total, then send it again."
        }
        CUSTOMER_ORDER_ALREADY_SENT_MESSAGE => "This order has already been sent.",
        _ => "",
    };
    if !exact.is_empty() {
        return exact.to_string();
    }
    message.to_string()
}

/// The hint line under a multi-select group's legend (W5):
/// the pick bounds in the customer's language. A group with
/// no effective bounds beyond "any number" reads as a plain
/// optional/required marker instead, handled by the caller.
pub fn option_bounds_hint(en: bool, min: usize, max: Option<usize>) -> String {
    match (en, max) {
        (true, Some(max)) if min > 0 => format!("Choose {min}\u{2013}{max}"),
        (true, Some(max)) => format!("Choose up to {max}"),
        (true, None) if min > 0 => format!("Choose at least {min}"),
        (true, None) => "Choose any number".to_string(),
        (false, Some(max)) if min > 0 => format!("{min}\u{301c}{max}つ選択"),
        (false, Some(max)) => format!("{max}つまで選択できます"),
        (false, None) if min > 0 => format!("{min}つ以上選択してください"),
        (false, None) => "いくつでも選択できます".to_string(),
    }
}
