// Back office interactions (vanilla JS, like every script in
// this app). Jobs: the shared confirm sheet for destructive
// and money actions (UX-X2), the change card (UX-C2), multiple-click
// proofing for form posts, the sidebar collapse, the
// sidebar menu search, the searchable combobox pickers,
// the shared unsaved-changes guard for editor forms, and
// the CSRF-header upload forms. (The EC store's product,
// variant, coupon, campaign and hero editors that this
// file was ported from were removed in Stage 3 Batch 9:
// their markup never existed in this app.)

// Print buttons (the table QR sheet, F-7): a plain
// window.print() behind a data hook, so no inline handler
// is needed under the CSP.
document.addEventListener("click", (event) => {
    const button = event.target.closest("[data-print-page]");
    if (button) {
        window.print();
    }
});

// Receipt preview format toggle: switches the sheet
// between the 80mm roll width and A4, and marks the
// chosen button. Pure presentation — printing uses
// whichever width is on screen.
document.addEventListener("click", (event) => {
    const button = event.target.closest("[data-receipt-format]");
    if (!button) {
        return;
    }
    const sheet = document.querySelector(".receipt-sheet");
    if (sheet) {
        sheet.classList.toggle(
            "receipt-a4",
            button.getAttribute("data-receipt-format") === "a4"
        );
    }
    document.querySelectorAll("[data-receipt-format]").forEach((other) => {
        other.classList.toggle("is-active", other === button);
    });
});

// The register's return landing (F-6): adding an item
// sends the cashier back to #current-order. The browser
// scrolls to the anchor; focus follows it so keyboard and
// screen-reader users land on the cart too, not just the
// scroll position.
(function () {
    if (window.location.hash !== "#current-order") {
        return;
    }
    const cart = document.getElementById("current-order");
    if (cart) {
        cart.focus({ preventScroll: true });
    }
})();

// Quantity steppers (the register's item page): the
// same behaviour as the customer menu's — buttons
// adjust the paired number input within its min/max.
document.querySelectorAll(".qty-stepper").forEach(function (stepper) {
  var input = stepper.querySelector(".qty-input");
  if (!input) {
    return;
  }
  stepper.querySelectorAll("[data-step]").forEach(function (button) {
    button.addEventListener("click", function () {
      var step = parseInt(button.getAttribute("data-step"), 10) || 0;
      var min = parseInt(input.getAttribute("min"), 10);
      var max = parseInt(input.getAttribute("max"), 10);
      var next = (parseInt(input.value, 10) || 0) + step;
      if (!isNaN(min)) {
        next = Math.max(min, next);
      }
      if (!isNaN(max)) {
        next = Math.min(max, next);
      }
      input.value = String(next);
      input.dispatchEvent(new Event("change", { bubbles: true }));
    });
  });
});

// Register slip quantity steppers: the -/+ buttons
// flank the line's quantity input inside its update
// form. A tap adjusts the input and lets the button's
// own submit run, so the line posts through the same
// update the Update button uses and the whole slip
// re-renders from the server (line amount, totals, tax
// rows) in one swap. The bounds mirror the server's
// own: 0 removes the line, and the shared cap is 20
// (the + button renders disabled at the cap).
document.addEventListener("click", (event) => {
    const button = event.target.closest ? event.target.closest(".pos-qty-form [data-qty-step]") : null;
    if (!button) {
        return;
    }
    const form = button.closest(".pos-qty-form");
    const input = form ? form.querySelector("input[name='quantity']") : null;
    if (!input) {
        return;
    }
    const step = parseInt(button.getAttribute("data-qty-step"), 10) || 0;
    const current = parseInt(input.value, 10);
    const base = isNaN(current) ? (parseInt(input.defaultValue, 10) || 0) : current;
    input.value = String(Math.min(20, Math.max(0, base + step)));
});

// The confirm sheet (UX-X2, README §1.4): one styled,
// bilingual modal for every confirmation on the staff pages.
// The layout renders the dialog with its catalogue labels;
// each confirmation brings its own title, consequence,
// action label and tone through data attributes
// (data-confirm or hx-confirm for the title, then
// data-confirm-detail, data-confirm-action and
// data-confirm-tone="danger"). Go back, Esc and the backdrop
// change nothing; the action runs the original submit once.
// Without the dialog element the form submits unasked, as it
// does without JavaScript.
const confirmSheet = (() => {
    const dialog = document.getElementById("confirm-sheet");
    if (!dialog || typeof dialog.showModal !== "function") {
        return null;
    }
    const title = dialog.querySelector("#confirm-sheet-title");
    const detail = dialog.querySelector("#confirm-sheet-detail");
    const back = dialog.querySelector("[data-confirm-back]");
    const go = dialog.querySelector("[data-confirm-go]");
    // How many and why, for a dish's Cancel button. The form that
    // opened the sheet sends them along (its hx-include).
    const fields = dialog.querySelector("#confirm-sheet-fields");
    const count = fields.querySelector("select");
    const reason = fields.querySelector("input");
    let onGo = null;
    let onBack = null;
    let opener = null;
    // The sheet ignores taps for a moment after it opens: a
    // double tap on the button that opened it would otherwise
    // answer it (or close it) unseen.
    const ARMING_MS = 400;
    let armTimer = null;
    back.addEventListener("click", () => dialog.close());
    // Tab and Shift+Tab loop inside the sheet: the
    // modal keeps the page inert, but Tab could still leave
    // for the browser's own controls (UW1-64).
    dialog.addEventListener("keydown", (event) => {
        if (event.key !== "Tab") {
            return;
        }
        event.preventDefault();
        const stops = [count, reason, back, go].filter((el) => el.offsetParent);
        const step = event.shiftKey ? stops.length - 1 : 1;
        stops[(stops.indexOf(document.activeElement) + step) % stops.length].focus();
    });
    // A click on the dialog box itself (not its body) is a
    // click on the backdrop.
    dialog.addEventListener("click", (event) => {
        if (event.target === dialog && !dialog.classList.contains("is-arming")) {
            dialog.close();
        }
    });
    go.addEventListener("click", () => {
        if (go.disabled || !onGo) {
            return;
        }
        go.disabled = true;
        const run = onGo;
        onGo = null;
        onBack = null;
        dialog.close();
        run();
    });
    dialog.addEventListener("close", () => {
        const cancelled = onBack;
        onGo = null;
        onBack = null;
        if (opener && opener.isConnected && typeof opener.focus === "function") {
            opener.focus();
        }
        opener = null;
        if (cancelled) {
            cancelled();
        }
    });
    return {
        // spec: { title, detail, action, danger, portions }
        open(spec, from, run, cancel) {
            if (dialog.open) {
                return;
            }
            title.textContent = spec.title;
            detail.textContent = spec.detail || "";
            detail.hidden = !spec.detail;
            if (spec.detail) {
                dialog.setAttribute("aria-describedby", "confirm-sheet-detail");
            } else {
                dialog.removeAttribute("aria-describedby");
            }
            fields.hidden = spec.portions === undefined;
            const portions = Number(spec.portions || 0);
            count.replaceChildren(...Array.from({ length: portions }, (_, i) => new Option(i + 1, i + 1)));
            count.value = portions || "";
            count.parentElement.hidden = portions === 0;
            reason.value = "";
            go.textContent = spec.action || dialog.dataset.defaultAction || "";
            go.classList.toggle("is-danger", !!spec.danger);
            go.disabled = false;
            opener = from || document.activeElement;
            onGo = run;
            onBack = cancel || (() => {});
            dialog.classList.add("is-arming");
            clearTimeout(armTimer);
            armTimer = setTimeout(() => dialog.classList.remove("is-arming"), ARMING_MS);
            dialog.showModal();
            back.focus();
        },
    };
})();

// One catalogue template slot filled (a string has at most
// one {}).
const fillSlot = (template, value) => (template || "").replace("{}", value);

// A typed yen amount as the page shows money (display only:
// the server records its own figure).
const yenText = (raw) => {
    const digits = String(raw || "").trim();
    return /^\d+$/.test(digits)
        ? "￥" + parseInt(digits, 10).toLocaleString("en-US")
        : digits;
};

// The sheet's content from an element's data attributes,
// with the title already resolved.
const sheetSpec = (el, title) => ({
    title,
    detail: el.dataset.confirmDetail || "",
    action: el.dataset.confirmAction || "",
    danger: el.dataset.confirmTone === "danger",
    portions: el.dataset.confirmPortions,
});

// The confirmations that depend on what was typed: a price
// change, a staff deactivation, a counter payment. Each
// reads its catalogue text from the form's data attributes;
// null when the form needs no question this time.
// UX-X4: yen fields carry thousands separators while
// typing. A typed amount reads the way the server reads it
// (validation.rs whole_number): full-width digits, commas, a
// yen sign and 円 are fine. Anything else (a minus sign, a
// decimal point, a letter) is NOT a number: characters are
// never dropped to make one, since "12.5" would become 125.
function yenDigits(value) {
    const text = halfWidth(value).replace(/^\u00A5/, "").replace(/円$/, "").replace(/,/g, "").trim();
    return /^\d+$/.test(text) ? text : "";
}
function halfWidth(value) {
    return String(value || "")
        .replace(/[\uFF01-\uFF5E]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0xFEE0))
        .replace(/\uFFE5/g, "\u00A5")
        .replace(/\u2212/g, "-")
        .trim();
}
// What a yen field posts: its digits, or what was typed when
// it is not an amount, so the server refuses it with a message.
function yenPosted(value) {
    return yenDigits(value) || String(value || "").trim();
}
function yenValue(field) {
    return field ? parseInt(yenDigits(field.value), 10) : NaN;
}

const submitConfirmation = (form) => {
    // Changing a menu price affects every future order:
    // ask only when the price actually changes, naming both
    // prices (orders already placed keep theirs).
    if (form.matches(".price-change-form") && form.dataset.confirmPrice) {
        const price = form.querySelector("[name=price_yen]");
        const original = form.dataset.originalPrice || "";
        if (price && original !== "" && yenDigits(price.value) !== ""
            && yenDigits(price.value) !== yenDigits(original)) {
            return {
                title: fillSlot(form.dataset.confirmPrice, yenText(yenDigits(price.value))),
                detail: fillSlot(form.dataset.confirmPriceDetail, yenText(original)),
                action: form.dataset.confirmPriceAction || "",
                danger: false,
            };
        }
    }
    // Deactivating a staff account locks a person out: ask
    // when an active account's Active box was unticked.
    if (form.matches(".staff-status-form") && form.dataset.confirmDeactivate) {
        const box = form.querySelector("[name=is_active]");
        if (form.dataset.wasActive === "true" && box && !box.checked) {
            return {
                title: form.dataset.confirmDeactivate,
                detail: form.dataset.confirmDeactivateDetail || "",
                action: form.dataset.confirmDeactivateAction || "",
                danger: true,
            };
        }
    }
    // A counter payment records real money: name the method
    // and the amount the counter will record (the typed part
    // when one is typed, else the amount due).
    if (form.matches(".counter-payment-form") && form.dataset.confirmCash) {
        const methodField = form.querySelector("[name=method]");
        const card = methodField && methodField.value === "card_external";
        const typed = form.querySelector("[name=amount_yen]");
        const amount = typed && /^\d+$/.test(yenDigits(typed.value)) && typed.value.trim() !== ""
            ? yenText(yenDigits(typed.value))
            : (form.dataset.amount || "");
        return {
            title: fillSlot(card ? form.dataset.confirmCard : form.dataset.confirmCash, amount),
            detail: "",
            action: form.dataset.confirmPayAction || "",
            danger: false,
        };
    }
    // An item return pays money back: ask with the number of
    // units. Quantities that cannot be read, or none at all,
    // go to the server, which refuses them with a message.
    if (form.matches(".bill-return-form") && form.dataset.confirmReturn) {
        const typed = Array.from(form.querySelectorAll("input[name^='qty_']"))
            .map((field) => field.value.trim())
            .filter((value) => value !== "");
        const units = typed.reduce((sum, value) => sum + parseInt(yenDigits(value), 10), 0);
        if (units > 0) {
            return {
                title: fillSlot(form.dataset.confirmReturn, units.toLocaleString("en-US")),
                detail: form.dataset.confirmDetail || "",
                action: form.dataset.confirmAction || "",
                danger: true,
            };
        }
    }
    return null;
};

// The confirmation for one submit: the submit button's own
// data-confirm first (PD-16), then the form's, then the
// typed-value questions above.
const confirmationFor = (form, submitter) => {
    if (submitter && submitter.dataset && submitter.dataset.confirm) {
        return sheetSpec(submitter, submitter.dataset.confirm);
    }
    if (form.dataset.confirm) {
        return sheetSpec(form, form.dataset.confirm);
    }
    return submitConfirmation(form);
};

// A form htmx submits: htmx's own handler on the form has
// already sent the request by the time a document-level
// submit listener runs, so a confirmation there could not
// stop it. Such forms are asked through htmx:confirm below.
const htmxOwnsForm = (form) =>
    !!window.htmx && (form.hasAttribute("hx-post") || form.hasAttribute("hx-get"));

// Plain forms: hold the submit, ask, and on the action
// re-submit once through the same button (its name, value
// and formaction travel with it).
document.addEventListener("submit", (event) => {
    const form = event.target;
    if (!form || form.tagName !== "FORM" || htmxOwnsForm(form)) {
        return;
    }
    if (form.dataset.confirmed === "1") {
        delete form.dataset.confirmed;
        return;
    }
    const submitter = event.submitter || null;
    const spec = confirmationFor(form, submitter);
    if (!spec || !confirmSheet) {
        return;
    }
    event.preventDefault();
    confirmSheet.open(spec, submitter || form, () => {
        form.dataset.confirmed = "1";
        if (submitter) {
            form.requestSubmit(submitter);
        } else {
            form.requestSubmit();
        }
    });
});

// htmx asks before it sends. Both kinds are answered here,
// never by the browser's box: an hx-confirm question (htmx
// passes it as detail.question) and the form questions
// above. Go back cancels the request outright (nothing is
// recorded); the action sends it once.
document.addEventListener("htmx:confirm", (event) => {
    const detail = event.detail || {};
    const elt = detail.elt;
    if (!elt) {
        return;
    }
    // A discount typed on the bill but not applied yet goes
    // first; the question then names the discounted amount.
    if (holdForDiscount(elt)) {
        event.preventDefault();
        return;
    }
    const submitter = detail.triggeringEvent && detail.triggeringEvent.submitter
        ? detail.triggeringEvent.submitter
        : null;
    let spec = null;
    if (detail.question) {
        const host = elt.closest ? (elt.closest("[hx-confirm]") || elt) : elt;
        spec = sheetSpec(host, detail.question);
    } else if (elt.tagName === "FORM") {
        spec = confirmationFor(elt, submitter);
    }
    if (!spec) {
        return;
    }
    event.preventDefault();
    if (!confirmSheet) {
        detail.issueRequest(true);
        return;
    }
    confirmSheet.open(spec, submitter || document.activeElement || elt, () => {
        detail.issueRequest(true);
    });
});

// The change card (UX-C2): the server renders it after a
// recorded cash payment (out of band into #change-card-slot,
// or in the page after a redirect). It shows for 5 s, or
// until tapped or Esc, whichever is first. Display only: no
// figure is computed here.
(() => {
    let timer = null;
    const dismiss = () => {
        if (timer) {
            clearTimeout(timer);
            timer = null;
        }
        document.querySelectorAll("[data-change-card]").forEach((card) => card.remove());
    };
    const arm = () => {
        const cards = document.querySelectorAll("[data-change-card]");
        if (!cards.length) {
            return;
        }
        // A newer card replaces an older one still showing.
        for (let i = 0; i < cards.length - 1; i += 1) {
            cards[i].remove();
        }
        const card = cards[cards.length - 1];
        if (card.dataset.armed === "1") {
            return;
        }
        card.dataset.armed = "1";
        if (timer) {
            clearTimeout(timer);
        }
        timer = setTimeout(dismiss, 5000);
    };
    document.addEventListener("click", (event) => {
        if (event.target.closest && event.target.closest("[data-change-card]")) {
            dismiss();
        }
    });
    document.addEventListener("keydown", (event) => {
        if (event.key === "Escape" && document.querySelector("[data-change-card]")) {
            dismiss();
        }
    });
    document.addEventListener("htmx:oobAfterSwap", arm);
    document.addEventListener("htmx:afterSettle", arm);
    arm();
})();

// A form's submit buttons, including buttons that live
// outside it and point at it with form="..." (the register
// action bar's Place order / Hold / Delete slip): the
// form's own elements collection lists both kinds.
const formSubmitters = (form) =>
    Array.from(form.elements).filter((el) => el.type === "submit");

// Multiple-click proofing for form posts, the same rule
// app.js applies on the storefront: the first submit marks
// the form and a repeat submit while the browser is still
// working on the first is stopped outright; the submit
// buttons disable a tick later, after the form's data is
// built, so the clicked button's own name/value (the bulk
// bar's action, for one) still reaches the server. This
// listener is registered after the confirmation listener
// above and skips any submit that was already cancelled,
// so declining a confirmation dialog never marks or
// disables a form. Only buttons this guard disabled are
// marked, so a control the server rendered disabled keeps
// its state.
document.addEventListener("submit", (event) => {
    const form = event.target;
    if (!form || form.tagName !== "FORM") {
        return;
    }
    if (event.defaultPrevented) {
        return;
    }
    if (form.dataset.submitting === "1") {
        event.preventDefault();
        return;
    }
    form.dataset.submitting = "1";
    const submitter = event.submitter;
    setTimeout(() => {
        if (submitter && submitter.type === "submit") {
            submitter.classList.add("is-working");
        }
        formSubmitters(form).forEach((b) => {
            if (!b.disabled) {
                b.dataset.guardDisabled = "1";
                b.disabled = true;
            }
        });
    }, 0);
});

// A page restored from the back/forward cache keeps its
// DOM, marks included: clear the guard's state so nothing
// restored from history sits disabled.
window.addEventListener("pageshow", (event) => {
    if (!event.persisted) {
        return;
    }
    document.querySelectorAll("form[data-submitting]").forEach((form) => {
        delete form.dataset.submitting;
    });
    document.querySelectorAll("[data-guard-disabled]").forEach((b) => {
        delete b.dataset.guardDisabled;
        b.disabled = false;
    });
    document.querySelectorAll(".is-working").forEach((b) => {
        b.classList.remove("is-working");
    });
});










// Unsaved-changes warning, shared by every editor form that
// opts in with data-unsaved-guard (product, top page, menus,
// shop settings): leaving with unsaved edits asks first, and
// the note beside the save button lights up so the state is
// visible before any leave attempt. Submitting clears the
// flag (the global multiple-click guard owns the in-flight
// state), and a read-only (archived) form never warns —
// nothing on it can change.
(() => {
    // One entry per live form: a form the server redrew takes
    // its state with it, so a saved page never warns for the
    // form it replaced.
    const guarded = new Map();
    const enhanceUnsavedGuard = (form) => {
        if (form.dataset.unsavedGuardReady) {
            return;
        }
        if (form.querySelector("fieldset[data-readonly]")) return;
        form.dataset.unsavedGuardReady = "1";
        const note = form.querySelector("[data-unsaved-note]");
        const saveButtons = Array.from(
            form.querySelectorAll("button[type=submit], input[type=submit]")
        ).filter((b) => !b.classList.contains("danger") && !b.hasAttribute("formaction"));
        saveButtons.forEach((b) => {
            b.disabled = true;
        });
        const state = { dirty: false, submitting: false };
        guarded.set(form, state);
        const mark = () => {
            state.dirty = true;
            if (note) note.hidden = false;
            saveButtons.forEach((b) => {
                b.disabled = false;
            });
        };
        const markUnlessSearch = (event) => {
            if (event.target.closest("[data-combobox-input], [data-tag-search]")) {
                return;
            }
            mark();
        };
        form.addEventListener("input", markUnlessSearch);
        form.addEventListener("change", mark);
        // A refused save comes back holding unsaved text: still
        // unsaved, and ready to be sent again at once.
        if (form.hasAttribute("data-unsaved-dirty")) {
            mark();
        }
    };
    window.addEventListener("beforeunload", (event) => {
        guarded.forEach((state, form) => {
            if (!form.isConnected) {
                guarded.delete(form);
            } else if (state.dirty && !state.submitting) {
                event.preventDefault();
            }
        });
    });
    // Leaving through the form's own save never asks. For a
    // plain submit that is known here, after every handler that
    // may have stopped it (the price question); an htmx save
    // leaves the page only when its answer says so.
    window.addEventListener("submit", (event) => {
        const state = guarded.get(event.target);
        if (state) {
            state.submitting = !event.defaultPrevented;
        }
    });
    document.addEventListener("htmx:beforeOnLoad", (event) => {
        const detail = event.detail || {};
        const state = guarded.get(detail.elt);
        if (state) {
            state.submitting = !!(detail.xhr && detail.xhr.getResponseHeader("HX-Redirect"));
        }
    });
    document.querySelectorAll("form[data-unsaved-guard]").forEach(enhanceUnsavedGuard);
    document.body.addEventListener("htmx:afterSwap", () => {
        document.querySelectorAll("form[data-unsaved-guard]").forEach(enhanceUnsavedGuard);
    });
})();



// Sidebar collapse: the toggle hides the whole sidebar for a
// wider work area and the floating corner button brings it
// back; the choice persists per browser. Without a stored
// choice the sidebar starts open on wide screens, as it
// always has; on narrow screens (the stacked layout, where
// the open sidebar pushes the page content far down) it
// starts closed, so the work area comes first.
(() => {
    const sidebar = document.querySelector("[data-admin-sidebar]");
    if (!sidebar) {
        return;
    }
    const buttons = document.querySelectorAll("[data-nav-toggle]");
    const KEY = "admin-sidebar-collapsed";
    const shell = document.querySelector(".admin-shell");
    const apply = (collapsed) => {
        sidebar.classList.toggle("is-collapsed", collapsed);
        if (shell) {
            shell.classList.toggle("is-nav-hidden", collapsed);
        }
        buttons.forEach((button) => {
            if (button.classList.contains("admin-nav-open")) {
                button.hidden = !collapsed;
            }
            if (button.classList.contains("admin-burger")) {
                button.setAttribute("aria-expanded", collapsed ? "false" : "true");
            }
            if (button.classList.contains("admin-nav-toggle")) {
                button.setAttribute("aria-expanded", collapsed ? "false" : "true");
                button.textContent = collapsed
                    ? document.body.dataset.textOpenMenu || "Open menu"
                    : document.body.dataset.textCloseMenu || "Close menu";
            }
        });
    };
    let collapsed = false;
    try {
        const stored = window.localStorage.getItem(KEY);
        collapsed = stored !== null
            ? stored === "1"
            : window.matchMedia("(max-width: 860px)").matches;
        // On phones the menu is a drawer (HTMX build): it
        // always starts closed, whatever the stored
        // desktop preference says — the preference itself
        // is left untouched for wide screens.
        if (window.matchMedia("(max-width: 860px)").matches) {
            collapsed = true;
        }
    } catch (error) {
        collapsed = false;
    }
    apply(collapsed);
    buttons.forEach((button) => {
        button.addEventListener("click", () => {
            collapsed = !collapsed;
            try {
                window.localStorage.setItem(KEY, collapsed ? "1" : "0");
            } catch (error) {
                // Persistence is a nicety; the toggle still works.
            }
            apply(collapsed);
        });
    });
    // Menu auto-hide on selection (Basnet's request): choosing
    // an admin menu entry hides the menu as the destination
    // loads; the collapsed choice is persisted so the next page
    // also starts with the menu hidden, and the floating open
    // button brings it back. Modified clicks (new tab/window)
    // leave this page's menu untouched.
    const navLinks = sidebar.querySelectorAll(".admin-nav a");
    navLinks.forEach((link) => {
        link.addEventListener("click", (event) => {
            if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) {
                return;
            }
            collapsed = true;
            try {
                window.localStorage.setItem(KEY, "1");
            } catch (error) {
                // Persistence is a nicety; the hide still applies.
            }
            apply(collapsed);
        });
    });
})();





// Sidebar menu search: typing in the box above the nav narrows
// the menu to the entries that match, by the Japanese label or
// by the English value (the link's path under /admin/, such as
// "products" or "settings/shop"), so the menu is searchable in
// both languages. A group heading stays while any of its
// entries match, and a heading that itself matches keeps its
// whole group. The filter only hides rows in the rendered
// page; the served markup and every link stay exactly as they
// are. Escape clears the box.
(() => {
    const input = document.querySelector("[data-nav-search]");
    const nav = document.querySelector(".admin-nav");
    if (!input || !nav) {
        return;
    }
    const empty = nav.querySelector("[data-nav-empty]");
    const entries = Array.from(nav.children);
    // The English value of a link: its path under /admin/.
    const linkValue = (el) =>
        (el.getAttribute("href") || "").toLowerCase().replace(/^\/admin\/?/, "");
    const apply = () => {
        const query = input.value.trim().toLowerCase();
        if (!query) {
            entries.forEach((el) => el.classList.remove("is-search-hidden"));
            if (empty) {
                empty.hidden = true;
            }
            return;
        }
        let anyVisible = false;
        let groupMatches = false;
        entries.forEach((el) => {
            if (el.classList.contains("admin-nav-heading")) {
                groupMatches = el.textContent.toLowerCase().includes(query);
                return;
            }
            if (el.tagName !== "A") {
                return;
            }
            const show =
                groupMatches ||
                el.textContent.toLowerCase().includes(query) ||
                linkValue(el).includes(query);
            el.classList.toggle("is-search-hidden", !show);
            if (show) {
                anyVisible = true;
            }
        });
        // A heading stays only while a following entry, up to
        // the next heading, is visible.
        let heading = null;
        let headingHasVisible = false;
        const settleHeading = () => {
            if (heading) {
                heading.classList.toggle("is-search-hidden", !headingHasVisible);
            }
        };
        entries.forEach((el) => {
            if (el.classList.contains("admin-nav-heading")) {
                settleHeading();
                heading = el;
                headingHasVisible = false;
                return;
            }
            if (el.tagName === "A" && !el.classList.contains("is-search-hidden")) {
                headingHasVisible = true;
            }
        });
        settleHeading();
        if (empty) {
            empty.hidden = anyVisible;
        }
    };
    input.addEventListener("input", apply);
    input.addEventListener("keydown", (event) => {
        if (event.key === "Escape") {
            input.value = "";
            apply();
        }
    });
})();



// Searchable combobox: a text input paired with the form's
// own select, for pickers whose option list can grow long
// (the option attach picker and the category/table filters).
// The operator can type to filter, or open the list and
// pick; the select keeps the posted name and value, so the
// server contract is unchanged, and it stays visible until
// this script enhances the wrapper. Typing clears the
// posted value until an option is picked, so a half-typed
// search can never submit a stale id. A select carrying
// data-parent-select filters its options to the parent
// select's current value (child options under their parent).
(() => {
    const closeAll = (except) => {
        document.querySelectorAll("[data-combobox].is-open").forEach((wrap) => {
            if (wrap !== except && wrap._comboboxClose) {
                wrap._comboboxClose();
            }
        });
    };
    document.addEventListener("click", (event) => {
        document.querySelectorAll("[data-combobox].is-open").forEach((wrap) => {
            if (!wrap.contains(event.target) && wrap._comboboxClose) {
                wrap._comboboxClose();
            }
        });
    });
    let comboboxSeq = 0;
    const enhanceCombobox = (wrap) => {
        if (wrap.dataset.comboboxReady) {
            return;
        }
        wrap.dataset.comboboxReady = "1";
        const input = wrap.querySelector("[data-combobox-input]");
        const select = wrap.querySelector("[data-combobox-select]");
        const toggle = wrap.querySelector("[data-combobox-toggle]");
        if (!input || !select) {
            return;
        }
        const form = wrap.closest("form");
        const parentSelect = select.dataset.parentSelect && form
            ? form.querySelector(`select[name="${select.dataset.parentSelect}"]`)
            : null;
        wrap.classList.add("is-enhanced");
        const list = document.createElement("ul");
        list.className = "admin-combobox-list";
        list.hidden = true;
        list.setAttribute("role", "listbox");
        comboboxSeq += 1;
        list.id = "admin-combobox-list-" + comboboxSeq;
        wrap.appendChild(list);
        input.setAttribute("role", "combobox");
        input.setAttribute("aria-haspopup", "listbox");
        input.setAttribute("aria-expanded", "false");
        input.setAttribute("aria-controls", list.id);
        let query = "";
        let activeBtn = null;
        let committedValue = select.value;
        const options = () => Array.from(select.options).map((opt) => ({
            value: opt.value,
            label: opt.textContent.trim(),
            parent: opt.dataset.parentId || "",
            disabled: opt.disabled,
            searchText: (opt.textContent.trim() + " " + opt.value).toLowerCase(),
        }));
        const selectedOption = () => options().find((o) => o.value !== "" && o.value === select.value) || null;
        const syncInput = () => {
            const chosen = selectedOption();
            input.value = chosen ? chosen.label : "";
        };
        const syncEnabled = () => {
            input.disabled = select.disabled;
            if (toggle) {
                toggle.disabled = select.disabled;
            }
            if (select.disabled && !list.hidden) {
                close();
            }
        };
        new MutationObserver(syncEnabled).observe(select, {
            attributes: true,
            attributeFilter: ["disabled"],
        });
        const render = () => {
            const q = query.trim().toLowerCase();
            const parentValue = parentSelect ? parentSelect.value : "";
            const items = options().filter((o) => {
                if (parentValue && o.value !== "" && o.parent !== parentValue) {
                    return false;
                }
                return !q || o.searchText.includes(q);
            });
            list.innerHTML = "";
            activeBtn = null;
            input.removeAttribute("aria-activedescendant");
            if (!items.length) {
                const li = document.createElement("li");
                li.className = "admin-combobox-empty";
                li.textContent = document.body.dataset.textNoMatches || "No matching items";
                list.appendChild(li);
                return;
            }
            items.forEach((o, idx) => {
                const li = document.createElement("li");
                const btn = document.createElement("button");
                btn.type = "button";
                btn.className = "admin-combobox-option";
                btn.textContent = o.label;
                btn.dataset.value = o.value;
                btn.setAttribute("role", "option");
                btn.id = list.id + "-opt-" + idx;
                btn.setAttribute("aria-selected", o.value !== "" && o.value === select.value ? "true" : "false");
                btn.disabled = o.disabled;
                btn.addEventListener("mousedown", (event) => {
                    event.preventDefault();
                    choose(o);
                });
                li.appendChild(btn);
                list.appendChild(li);
            });
        };
        const open = () => {
            if (select.disabled) {
                return;
            }
            closeAll(wrap);
            render();
            list.hidden = false;
            wrap.classList.add("is-open");
            input.setAttribute("aria-expanded", "true");
        };
        const close = (restore = true) => {
            list.hidden = true;
            wrap.classList.remove("is-open");
            input.setAttribute("aria-expanded", "false");
            input.removeAttribute("aria-activedescendant");
            query = "";
            // A search that was abandoned mid-typing restores
            // the committed selection; clearing a field is
            // done by picking its blank option, never by
            // half-typing and walking away.
            if (restore && select.value !== committedValue) {
                select.value = committedValue;
                notifyDependents();
            }
            syncInput();
        };
        wrap._comboboxClose = close;
        const choose = (o) => {
            select.value = o.value;
            committedValue = o.value;
            select.dispatchEvent(new Event("change", { bubbles: true }));
            query = "";
            syncInput();
            close(false);
            input.focus();
        };
        const refresh = () => {
            const parentValue = parentSelect ? parentSelect.value : "";
            const chosen = selectedOption();
            if (parentValue && chosen && chosen.parent !== parentValue) {
                select.value = "";
                select.dispatchEvent(new Event("change", { bubbles: true }));
            }
            committedValue = select.value;
            query = "";
            syncInput();
            if (!list.hidden) {
                render();
            }
        };
        if (parentSelect) {
            parentSelect.addEventListener("change", refresh);
            (parentSelect._comboboxDependents ||= []).push(refresh);
        }
        const notifyDependents = () => {
            (select._comboboxDependents || []).forEach((fn) => fn());
        };
        select.addEventListener("change", syncInput);
        input.addEventListener("focus", open);
        input.addEventListener("click", open);
        input.addEventListener("input", () => {
            if (select.value !== "") {
                select.value = "";
                notifyDependents();
            }
            query = input.value;
            open();
        });
        input.addEventListener("keydown", (event) => {
            const buttons = Array.from(list.querySelectorAll(".admin-combobox-option:not(:disabled)"));
            if (event.key === "ArrowDown" || event.key === "ArrowUp") {
                event.preventDefault();
                if (list.hidden) {
                    open();
                }
                if (!buttons.length) {
                    return;
                }
                let index = buttons.indexOf(activeBtn);
                index = event.key === "ArrowDown"
                    ? Math.min(index + 1, buttons.length - 1)
                    : Math.max(index - 1, 0);
                if (activeBtn) {
                    activeBtn.classList.remove("is-active");
                }
                activeBtn = buttons[index];
                activeBtn.classList.add("is-active");
                input.setAttribute("aria-activedescendant", activeBtn.id);
                activeBtn.scrollIntoView({ block: "nearest" });
            } else if (event.key === "Enter") {
                if (!list.hidden) {
                    const target = activeBtn || buttons[0];
                    if (target) {
                        event.preventDefault();
                        const found = options().find((o) => o.value === target.dataset.value);
                        if (found) {
                            choose(found);
                        }
                    }
                }
            } else if (event.key === "Escape") {
                if (!list.hidden) {
                    event.preventDefault();
                    close();
                }
            }
        });
        input.addEventListener("blur", () => {
            setTimeout(() => {
                if (!list.hidden) {
                    close();
                }
            }, 120);
        });
        if (toggle) {
            toggle.addEventListener("click", () => {
                if (list.hidden) {
                    input.focus();
                    open();
                } else {
                    close();
                }
            });
        }
        syncEnabled();
        syncInput();
    };
    document.querySelectorAll("[data-combobox]").forEach(enhanceCombobox);
    document.body.addEventListener("htmx:afterSwap", () => {
        document.querySelectorAll("[data-combobox]").forEach(enhanceCombobox);
    });
})();

// Forms marked data-autosubmit send themselves when a
// select inside them changes. The register's table
// picker is the one user: choosing a table binds the
// register to it at once (the same GET the Open register
// button submits), so the picker's choice always reaches
// the menu's Add forms. Without this script the button
// remains and the flow is unchanged. The combobox's
// picks arrive here as the select's change event, like
// a native pick.
document.addEventListener("change", (event) => {
    const select = event.target;
    if (!select || select.tagName !== "SELECT") {
        return;
    }
    const form = select.closest("form[data-autosubmit]");
    if (form) {
        form.requestSubmit();
    }
});








// The amount the counter will record: the part typed in
// the form's amount field (DV-20 split payment) when it
// holds a whole number of at least 1, otherwise the form's
// balance due.
function counterCollectYen(form) {
    const field = form.querySelector("[name='amount_yen']");
    const typed = yenValue(field);
    // The counter slip's amount is the server's quote, not a
    // typed part: it counts as it is, a zero included.
    if (field && field.type === "hidden" && !Number.isNaN(typed)) {
        return typed;
    }
    if (!Number.isNaN(typed) && typed >= 1) {
        return typed;
    }
    return parseInt(form.dataset.collectYen || "0", 10);
}

// The counter payment form live change readout: while
// staff type the tendered amount, show the change to hand
// back (tendered minus the amount the counter will
// record). Display only — the server computes and stores
// the authoritative change on the payment itself.
document.querySelectorAll(".counter-payment-form").forEach(function (form) {
    // The payment panel (UX-C1) drives its own change box.
    if (form.hasAttribute("data-pay-panel")) {
        return;
    }
    const tendered = form.querySelector("[name=tendered_yen]");
    const method = form.querySelector("[name=method]");
    const readout = form.querySelector("[data-change-readout]");
    const amount = form.querySelector("[data-change-amount]");
    if (!tendered || !method || !readout || !amount) {
        return;
    }
    const prefix = readout.querySelector("[data-change-prefix]");
    const part = form.querySelector("[name='amount_yen']");
    function update() {
        const tenderedYen = yenValue(tendered);
        const change = tenderedYen - counterCollectYen(form);
        if (method.value !== "cash" || Number.isNaN(tenderedYen) || change < 0) {
            readout.hidden = true;
            return;
        }
        if (change > 0) {
            if (prefix) {
                prefix.hidden = false;
            }
            amount.textContent = "\uFFE5" + change.toLocaleString("en-US");
        } else {
            // Exact payment: name it with the form's
            // localised no-change line, so the operator
            // is not left with a blank change field.
            if (prefix) {
                prefix.hidden = true;
            }
            amount.textContent = readout.dataset.noChangeText || "";
        }
        readout.hidden = false;
    }
    tendered.addEventListener("input", update);
    method.addEventListener("change", update);
    if (part) {
        part.addEventListener("input", update);
    }
    update();
});

// Register slip tabs + menu view modes (full
// register, 2026-12-02): the slip's Receipt info / Order
// list tabs, and the menu toolbar's Tile / List / Search /
// Custom item modes with a live name filter. Progressive
// enhancement throughout: with no JS the order list, the
// tile grid and the custom item details all stay reachable,
// and every action remains the server form it always was.
(() => {
    // The slip's active tab is view state: it is kept
    // here and re-applied after every slip swap, so
    // adding a line never bounces the operator back to
    // the default tab. Clicks are delegated because
    // the slip fragment is swapped wholesale.
    let slipActiveTab = "list";
    function applySlipTab() {
        document.querySelectorAll("[data-slip-tab]").forEach((other) =>
            other.classList.toggle(
                "is-active",
                other.getAttribute("data-slip-tab") === slipActiveTab
            )
        );
        document.querySelectorAll("[data-slip-panel]").forEach((panel) => {
            panel.hidden = panel.getAttribute("data-slip-panel") !== slipActiveTab;
        });
    }
    document.addEventListener("click", (event) => {
        const tab = event.target.closest ? event.target.closest("[data-slip-tab]") : null;
        if (!tab) {
            return;
        }
        slipActiveTab = tab.getAttribute("data-slip-tab");
        applySlipTab();
    });
    document.body.addEventListener("htmx:afterSwap", (event) => {
        if (event.target && event.target.querySelector && event.target.querySelector("[data-slip-tab]")) {
            applySlipTab();
        }
    });

    const modeButtons = Array.from(document.querySelectorAll("[data-pos-mode]"));
    const grid = document.querySelector("[data-pos-grid]");
    if (!modeButtons.length || !grid) {
        return;
    }
    const list = document.querySelector("[data-pos-list]");
    const searchRow = document.querySelector("[data-pos-search-row]");
    const searchInput = document.querySelector("[data-pos-search]");
    const customPanel = document.getElementById("pos-custom-panel");

    function applyFilter() {
        const needle = (searchInput ? searchInput.value : "").trim().toLowerCase();
        document.querySelectorAll("[data-pos-panel]").forEach((panel) => {
            let anyVisible = false;
            panel.querySelectorAll("[data-name]").forEach((el) => {
                // The registered and the English name, whichever is shown.
                const names = el.getAttribute("data-search") || el.getAttribute("data-name");
                const hit = !needle || names.toLowerCase().includes(needle);
                el.hidden = !hit;
                if (hit) {
                    anyVisible = true;
                }
            });
            panel.hidden = needle !== "" && !anyVisible;
        });
        // Popular today (UX-C6) steps aside while searching.
        const popular = document.querySelector("[data-pos-popular]");
        if (popular) {
            popular.hidden = needle !== "";
        }
    }
    if (searchInput) {
        searchInput.addEventListener("input", applyFilter);
    }

    modeButtons.forEach((button) => {
        button.addEventListener("click", () => {
            const mode = button.getAttribute("data-pos-mode");
            modeButtons.forEach((other) =>
                other.classList.toggle("is-active", other === button)
            );
            if (mode === "custom") {
                if (customPanel) {
                    customPanel.open = true;
                    const nameField = customPanel.querySelector("input[name='name']");
                    if (nameField) {
                        nameField.focus();
                    }
                }
                return;
            }
            if (customPanel) {
                customPanel.open = false;
            }
            const showList = mode === "list";
            grid.hidden = showList;
            if (list) {
                list.hidden = !showList;
            }
            if (searchRow) {
                searchRow.hidden = mode !== "search";
            }
            if (mode === "search" && searchInput) {
                searchInput.focus();
            }
            applyFilter();
        });
    });
})();

// Register SP summary bar (2026-12-02): on phone widths the
// order panel sits below the menu, so a fixed bar keeps the
// running total visible and one tap from the panel itself.
// Progressive enhancement, presentation only — the bar is
// built from the server-rendered total and links to the
// panel's existing anchor; with no JS there is simply no bar.
(() => {
    const total = document.querySelector(".register-total");
    const panel = document.getElementById("current-order");
    // The counter-entry action bar has its own slip button with
    // the total; a second bar would lie on top of Place order.
    if (!total || !panel || document.querySelector("[data-slip-toggle]")) {
        return;
    }
    const bar = document.createElement("a");
    bar.className = "register-sp-bar";
    bar.href = "#current-order";
    const label = document.createElement("span");
    label.textContent = document.body.dataset.textCurrentOrder || "Current order";
    const amount = document.createElement("strong");
    amount.textContent = total.textContent.replace(/^Total\s*/, "");
    bar.append(label, amount);
    document.body.appendChild(bar);
    document.body.classList.add("has-sp-bar");
})();

// Tendered-amount numpad: a big keypad beside the counter
// payment form's tendered field. It only types into the
// existing input and fires the same input event a keyboard
// does, so the change readout and the submit path are
// untouched. Presentation only; with no JS the plain input
// remains. The quick-cash keys ADD to the amount (DV-11:
// two 1,000 notes then a 5,000 make 7,000); "Exact" sets the
// amount the counter will collect; "Clear" sets 0. The two
// worded keys take their labels from the form's data
// attributes (catalogue text).
(() => {
    const buildPad = (form) => {
        if (!form || form.querySelector(".tender-numpad")) {
            return;
        }
        const input = form.querySelector("input[name='tendered_yen']");
        if (!input || input.type === "hidden") {
            return;
        }
        const keys = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "00", "0", "del",
            "+1000", "+5000", "+10000", "C", "exact"];
        const quick = { "+1000": 1000, "+5000": 5000, "+10000": 10000 };
        const pad = document.createElement("div");
        pad.className = "tender-numpad";
        pad.setAttribute("aria-label", form.dataset.padLabel || "");
        const apply = (next) => {
            input.value = next;
            input.dispatchEvent(new Event("input", { bubbles: true }));
        };
        keys.forEach((key) => {
            const button = document.createElement("button");
            button.type = "button";
            if (key === "del") {
                button.textContent = "\u232B";
            } else if (key === "C") {
                button.textContent = form.dataset.padClear || "C";
            } else if (key === "exact") {
                button.textContent = form.dataset.padExact || "=";
                button.className = "tender-numpad-exact";
            } else if (quick[key]) {
                button.textContent = "+\uFFE5" + quick[key].toLocaleString("en-US");
            } else {
                button.textContent = key;
            }
            button.setAttribute("data-pad-key", key);
            button.addEventListener("click", () => {
                const digits = yenDigits(input.value);
                if (key === "C") {
                    apply("0");
                } else if (key === "del") {
                    apply(digits.slice(0, -1));
                } else if (quick[key]) {
                    apply(String((parseInt(digits, 10) || 0) + quick[key]));
                } else if (key === "exact") {
                    apply(String(counterCollectYen(form)));
                } else {
                    const next = (digits + key).replace(/^0+(?=\d)/, "").slice(0, 9);
                    apply(next);
                }
                input.focus({ preventScroll: true });
            });
            pad.appendChild(button);
        });
        input.insertAdjacentElement("afterend", pad);
    };
    buildPad(document.querySelector(".counter-payment-form"));
    // Every payment panel (UX-C1: S-12 and the register's
    // Pay now) carries the keypad, rebuilt after any swap.
    document.querySelectorAll("[data-pay-panel]").forEach(buildPad);
    document.body.addEventListener("htmx:afterSettle", () => {
        document.querySelectorAll("[data-pay-panel]").forEach(buildPad);
    });
    // The bill page swaps its payment form in and out of
    // #bill-body (discount saves, payments, unlock): rebuild
    // the pad on the swapped-in form, or the cashier loses
    // the keypad after the first swap.
    document.body.addEventListener("htmx:afterSwap", (event) => {
        const target = event.target;
        if (!target || !target.closest) {
            return;
        }
        const body = target.id === "bill-body" ? target : target.closest("#bill-body");
        if (body) {
            buildPad(body.querySelector(".counter-payment-form"));
        }
    });
})();
// Role picker (W2): choosing a role on the staff account
// form ticks exactly that role's permission bundle, so
// what the admin sees ticked is what the save stores
// (the server applies the same bundle again — this is a
// convenience, never the enforcement). Custom ("") leaves
// the checkboxes as they are.
(() => {
    const select = document.querySelector("[data-role-select]");
    if (!select) return;
    select.addEventListener("change", () => {
        const option = select.options[select.selectedIndex];
        const perms = (option.getAttribute("data-perms") || "")
            .split(",")
            .filter(Boolean);
        // A preset-only key (UQ5-9) follows the role: Custom
        // never holds it.
        document.querySelectorAll("[data-perm-locked]").forEach((box) => {
            box.checked = perms.includes(box.getAttribute("data-perm-locked"));
        });
        if (!option.value) return;
        document
            .querySelectorAll('input[type="checkbox"][name^="perm_"]')
            .forEach((box) => {
                box.checked = perms.includes(box.name.slice("perm_".length));
            });
    });
})();


// Additional branches (DV-4): the checklist only matters for
// the Administrator role (the server clears it for any other
// role), so it shows only while that role is selected. Without
// JavaScript it always shows.
// The form region is replaced by htmx after a save, so the
// listener is delegated and the state re-synced on every swap.
(() => {
    const sync = () => {
        const select = document.querySelector("[data-role-select]");
        const box = document.querySelector("[data-extra-branches]");
        if (!select || !box) return;
        box.hidden = select.value !== "administrator";
    };
    document.addEventListener("change", (event) => {
        if (event.target.matches && event.target.matches("[data-role-select]")) sync();
    });
    document.addEventListener("htmx:afterSwap", sync);
    sync();
})();


// Icons-only sidebar (reskin build): the side menu collapses
// to an icon rail, Basnet's back-office shape. The choice
// persists per browser, like the open/closed state.
(() => {
    const toggle = document.querySelector("[data-icons-toggle]");
    const shell = document.querySelector(".admin-shell");
    if (!toggle || !shell) {
        return;
    }
    const KEY = "admin-sidebar-icons";
    const apply = (icons) => {
        shell.classList.toggle("is-icons", icons);
        toggle.setAttribute("aria-pressed", icons ? "true" : "false");
    };
    let icons = false;
    try {
        icons = window.localStorage.getItem(KEY) === "1";
    } catch (error) {
        icons = false;
    }
    apply(icons);
    toggle.addEventListener("click", () => {
        icons = !icons;
        try {
            window.localStorage.setItem(KEY, icons ? "1" : "0");
        } catch (error) {
            // Persistence is a nicety; the toggle still works.
        }
        apply(icons);
    });
})();

// Category registration screen (reskin build): the add-row
// button appends a blank row from the sheet's row template and
// numbers its fields so the one-save POST picks the new row up
// as a create. The template (not a clone of an existing row)
// means a new shop, whose only row is the read-only system
// category, can add its first category here too; new rows start
// visible, as on the New Category page. Delegated: Save all swaps
// the whole sheet (button included), so the handler finds its
// form at click time instead of holding the first button.
document.addEventListener("click", (event) => {
    const button = event.target.closest ? event.target.closest("[data-cat-add]") : null;
    if (!button) {
        return;
    }
    const form = button.closest("form");
    const countInput = form ? form.querySelector("[data-cat-count]") : null;
    const template = form ? form.querySelector("template[data-cat-row-template]") : null;
    const body = form ? form.querySelector(".cat-bulk-table tbody") : null;
    if (!form || !countInput || !template || !body || !template.content.firstElementChild) {
        return;
    }
    const next = parseInt(countInput.value, 10) || form.querySelectorAll(".cat-row").length;
    const row = template.content.firstElementChild.cloneNode(true);
    row.querySelectorAll("[name]").forEach((field) => {
        field.name = field.name.replace("__N__", String(next));
    });
    body.appendChild(row);
    countInput.value = String(next + 1);
    countInput.dispatchEvent(new Event("change", { bubbles: true }));
    const nameField = row.querySelector("input[type=text]");
    if (nameField) {
        nameField.focus();
    }
});

// ------------------------------------------------------------------
// HTMX build (2026-12-03): the staff surface's fragment wiring.
// CSRF rides the x-csrf-token header the middleware already
// honours; the token is read from a csrf_token field the
// middleware injected into this page (the shell's logout form
// guarantees one exists). Polls defer while the operator is
// interacting with the region they would replace (the RP-09
// lesson, carried to fragment swaps).
// ------------------------------------------------------------------
(() => {
    if (!window.htmx) {
        return;
    }
    document.body.addEventListener("htmx:configRequest", (event) => {
        const tokenInput = document.querySelector('input[name="csrf_token"]');
        if (tokenInput && tokenInput.value) {
            event.detail.headers["x-csrf-token"] = tokenInput.value;
        }
        // Register adds: the slip on screen is the single
        // source of truth for the tax context — a tile
        // form rendered before a context switch carries
        // the old hidden field, so the parameter is
        // rewritten from the slip's own marker (HTMX
        // build; the no-JS path never switches without a
        // full navigation, so its fields are never stale).
        const path = event.detail.path || "";
        if (path.startsWith("/admin/counter-entry/")) {
            const slip = document.getElementById("current-order");
            if (slip) {
                const context = slip.getAttribute("data-tax-context");
                if (context) {
                    event.detail.parameters.tax_context = context;
                } else if ("tax_context" in event.detail.parameters) {
                    delete event.detail.parameters.tax_context;
                }
            }
        }
    });
    // In-flight disabling for htmx forms: the forms
    // opt in with hx-disabled-elt, but the bundled
    // htmx build never applies it (verified in the
    // browser: the attribute is present and the
    // request fires, yet nothing disables). The
    // bridge honours the markup as written: while a
    // request from an opted-in form is in flight, its
    // submit buttons are disabled; they are restored
    // when the request settles, whatever the outcome.
    const inFlightButtons = new Map();
    // UX-X3: the button that started the request shows the
    // working spinner (it sits in the button's padding, so
    // the label and the width do not move).
    let lastSubmitter = null;
    document.addEventListener("submit", (event) => {
        lastSubmitter = event.submitter || null;
    }, true);
    const working = new Map();
    document.body.addEventListener("htmx:beforeRequest", (event) => {
        const elt = event.detail.elt;
        if (!elt || !elt.closest) {
            return;
        }
        // A control that names itself (hx-disabled-elt="this",
        // the Printers page's Test print) disables only itself.
        if (elt.tagName !== "FORM" && elt.getAttribute("hx-disabled-elt") === "this") {
            elt.disabled = true;
            elt.classList.add("is-working");
            inFlightButtons.set(elt, [elt]);
            working.set(elt, elt);
            return;
        }
        // A line that polls its own state inside a form (the test
        // print result) is not a submission of that form, and it
        // swaps itself out, so it could never restore the buttons.
        if (elt.hasAttribute("data-inflight-skip")) {
            return;
        }
        const form = elt.tagName === "FORM" ? elt : elt.closest("form");
        if (!form || !form.hasAttribute("hx-disabled-elt")) {
            return;
        }
        // form.elements includes submit buttons that sit
        // outside the form (form="..."), such as the
        // register's Place order in the action bar.
        const buttons = formSubmitters(form);
        buttons.forEach((button) => {
            button.disabled = true;
        });
        inFlightButtons.set(elt, buttons);
        const starter = lastSubmitter && buttons.includes(lastSubmitter)
            ? lastSubmitter
            : (elt.tagName === "BUTTON" && buttons.includes(elt) ? elt : null);
        lastSubmitter = null;
        if (starter) {
            starter.classList.add("is-working");
            working.set(elt, starter);
        }
    });
    document.body.addEventListener("htmx:afterRequest", (event) => {
        const elt = event.detail.elt;
        const buttons = elt ? inFlightButtons.get(elt) : null;
        if (buttons) {
            buttons.forEach((button) => {
                button.disabled = false;
            });
            inFlightButtons.delete(elt);
        }
        const starter = elt ? working.get(elt) : null;
        if (starter) {
            starter.classList.remove("is-working");
            working.delete(elt);
        }
    });
    // A refresh already on its way when the question opened.
    document.body.addEventListener("htmx:beforeSwap", (event) => {
        const elt = event.detail.requestConfig && event.detail.requestConfig.elt;
        if (elt && elt.hasAttribute("data-poll") && document.querySelector(".confirm-sheet[open]")) {
            event.detail.shouldSwap = false;
        }
    });
    document.body.addEventListener("htmx:beforeRequest", (event) => {
        const elt = event.detail.elt;
        if (!elt || !elt.hasAttribute || !elt.hasAttribute("data-poll")) {
            return;
        }
        if (document.hidden) {
            event.preventDefault();
            return;
        }
        const targetSelector = elt.getAttribute("hx-target");
        const region = targetSelector ? document.querySelector(targetSelector) : elt;
        if (!region) {
            return;
        }
        // A question on screen belongs to a form in the region: a
        // refresh would take the form away and the answer with it.
        if (document.querySelector(".confirm-sheet[open]")) {
            event.preventDefault();
            return;
        }
        const active = document.activeElement;
        if (active && region.contains(active) &&
            /^(INPUT|TEXTAREA|SELECT)$/.test(active.tagName)) {
            event.preventDefault();
            return;
        }
        // A refusal just shown at an order stays readable.
        if (region.querySelector("[data-refusal]") && Date.now() - refusalShownAt < 15000) {
            event.preventDefault();
            return;
        }
        // An open <details> marked data-keep-open (the order
        // card's Details, Rail) does not hold the refresh: it
        // is reopened after the swap. Any other open
        // <details> still holds it.
        if (region.querySelector("details[open]:not([data-keep-open])")) {
            event.preventDefault();
            return;
        }
        // The billing floor in rearrange mode keeps its drag
        // state: no refresh until Done.
        const bar = region.querySelector("[data-rearrange-bar]");
        if (bar && !bar.hidden) {
            event.preventDefault();
        }
    });
})();

// Branch switch with a slip on screen (audit §2): the header
// branch select normally submits on change via its inline
// handler; when a register slip with lines is open, the
// confirm sheet asks first ("Switch to {branch}?", naming the
// slip's branch). The capture-phase listener runs before the
// inline handler, so on this path the attribute comes off and
// this handler owns the submit. Delegated, because the
// switcher is re-rendered out of band.
(() => {
    let current = null;
    document.addEventListener("focusin", (event) => {
        if (event.target && event.target.id === "admin-branch-select") {
            current = event.target.value;
        }
    });
    document.addEventListener("change", (event) => {
        const select = event.target;
        if (!select || select.id !== "admin-branch-select") {
            return;
        }
        const slip = document.querySelector("[data-slip-active]");
        if (!slip || !confirmSheet) {
            return;
        }
        select.removeAttribute("onchange");
        const previous = current !== null
            ? current
            : (Array.from(select.options).find((o) => o.defaultSelected) || select.options[0]).value;
        const target = select.options[select.selectedIndex];
        const spec = {
            title: fillSlot(select.dataset.confirmTemplate, target ? target.textContent.trim() : ""),
            detail: fillSlot(select.dataset.confirmDetailTemplate, slip.getAttribute("data-slip-active")),
            action: select.dataset.confirmAction || "",
            danger: false,
        };
        confirmSheet.open(spec, select, () => {
            current = select.value;
            select.form.submit();
        }, () => {
            select.value = previous;
        });
    }, true);
})();

// KDS portrait tabs (N2): the columns container carries
// the active tab; buttons live inside the swapped
// fragment, so clicks are delegated. The active tab is
// view state: it is kept here and re-applied after
// every board swap (action posts and the poll alike),
// so working the Cooking or Ready tab never bounces
// the board back to Placed.
let kdsActiveTab = "placed";
function applyKdsTab() {
    const columns = document.querySelector(".kds-columns");
    if (!columns) {
        return;
    }
    columns.setAttribute("data-kds-tab", kdsActiveTab);
    document.querySelectorAll(".kds-tabs [data-kds-tab-button]").forEach((other) => {
        const on = other.getAttribute("data-kds-tab-button") === kdsActiveTab;
        other.classList.toggle("is-active", on);
        other.setAttribute("aria-pressed", on ? "true" : "false");
    });
}
document.addEventListener("click", (event) => {
    const button = event.target.closest ? event.target.closest("[data-kds-tab-button]") : null;
    if (!button) {
        return;
    }
    kdsActiveTab = button.getAttribute("data-kds-tab-button");
    applyKdsTab();
});
document.body.addEventListener("htmx:afterSwap", (event) => {
    if (event.target && event.target.querySelector && event.target.querySelector(".kds-columns")) {
        applyKdsTab();
    }
});

// UX-K6: the role preset last chosen on the orders board is
// kept per device, in a cookie so the server's first render
// already lists the right orders. The buttons themselves are
// ordinary board requests.
document.addEventListener("click", (event) => {
    const button = event.target.closest ? event.target.closest("[data-board-preset]") : null;
    if (button) {
        document.cookie = "board_preset=" + button.dataset.boardPreset
            + "; path=/admin; max-age=31536000; samesite=lax";
    }
}, true);

// One tap, one step. A board redraws under the finger: after a
// tap the next card slides into the same place, so the second
// half of a double tap would move an order nobody chose, or
// the same order twice. An advance form names the order and
// the status it was drawn for (data-advance), and a tap on it
// is dropped when
// - that order's move is still being sent;
// - another control was there when the finger went down;
// - the board changed a moment ago and this place showed
//   something else before.
// Quick taps on other cards that did not move are untouched.
// The server checks the same status again.
(() => {
    const AFTER_ACTION_MS = 800;
    const AFTER_POLL_MS = 400;
    const NEAR_PX = 48;
    const sending = new Map();
    const isSending = (key) => Date.now() - (sending.get(key) || 0) < 10000;
    let pressed = null;
    let lastTap = null;
    let before = [];
    let swappedAt = 0;
    let quietMs = 0;
    // Polls that started before the latest action are out of
    // date: their answer would draw the old board again.
    let actions = 0;
    const startedAt = new WeakMap();
    const answered = new WeakSet();
    const buttonAt = (target) => (target && target.closest
        ? target.closest("[data-advance] button[type=submit]") : null);
    const keyOf = (button) => (button ? button.closest("[data-advance]").getAttribute("data-advance") : "");
    const isPoll = (elt) => Boolean(elt && elt.hasAttribute && elt.hasAttribute("data-poll"));

    document.addEventListener("pointerdown", (event) => {
        pressed = keyOf(buttonAt(event.target));
    }, true);
    document.addEventListener("click", (event) => {
        const button = buttonAt(event.target);
        if (!button) {
            return;
        }
        const key = keyOf(button);
        const byPointer = event.detail > 0;
        const down = pressed;
        pressed = null;
        let drop = isSending(key);
        if (!drop && byPointer) {
            drop = down !== null && down !== key;
            if (!drop && Date.now() - swappedAt < quietMs) {
                const x = event.clientX;
                const y = event.clientY;
                const was = before.find((old) => x >= old.left && x <= old.right
                    && y >= old.top && y <= old.bottom);
                const again = lastTap && lastTap.key !== key
                    && Math.hypot(x - lastTap.x, y - lastTap.y) < NEAR_PX;
                drop = !was || was.key !== key || Boolean(again);
            }
        }
        if (drop) {
            event.preventDefault();
            event.stopImmediatePropagation();
            return;
        }
        if (byPointer) {
            lastTap = { key, x: event.clientX, y: event.clientY };
        }
    }, true);

    const formKey = (elt) => (elt && elt.getAttribute ? elt.getAttribute("data-advance") : null);
    // On the document: the refresh rules on the body may still
    // cancel a poll, and a cancelled request never ends.
    document.addEventListener("htmx:beforeRequest", (event) => {
        if (event.defaultPrevented) {
            return;
        }
        const elt = event.detail.elt;
        if (isPoll(elt)) {
            startedAt.set(event.detail.xhr, actions);
            return;
        }
        actions += 1;
        if (formKey(elt)) {
            sending.set(formKey(elt), Date.now());
        }
    });
    document.body.addEventListener("htmx:beforeSwap", (event) => {
        const detail = event.detail;
        const elt = detail.requestConfig ? detail.requestConfig.elt : null;
        const poll = isPoll(elt);
        if (poll && startedAt.has(detail.xhr) && startedAt.get(detail.xhr) !== actions) {
            detail.shouldSwap = false;
            return;
        }
        answered.add(detail.xhr);
        if (!detail.shouldSwap) {
            return;
        }
        before = Array.from(document.querySelectorAll("[data-advance] button[type=submit]"), (button) => {
            const box = button.getBoundingClientRect();
            return { key: keyOf(button), left: box.left, right: box.right, top: box.top, bottom: box.bottom };
        });
        // A refresh never shortens the pause after an action.
        const left = swappedAt + quietMs - Date.now();
        swappedAt = Date.now();
        quietMs = poll ? Math.max(AFTER_POLL_MS, left) : AFTER_ACTION_MS;
    });
    document.body.addEventListener("htmx:afterRequest", (event) => {
        const config = event.detail.requestConfig;
        const elt = config ? config.elt : event.detail.elt;
        if (isPoll(elt)) {
            return;
        }
        actions += 1;
        if (formKey(elt)) {
            sending.delete(formKey(elt));
        }
        // Two cards tapped in a row on a board that is replaced
        // whole: the first answer took away the board the second
        // one was sent from, so its answer went nowhere. The
        // board on screen asks again.
        const target = event.detail.target;
        const live = target && target.id && !target.isConnected && !answered.has(event.detail.xhr)
            ? document.getElementById(target.id) : null;
        if (event.detail.successful !== false && live && isPoll(live)) {
            window.htmx.ajax("GET", live.getAttribute("hx-get"), {
                target: live,
                swap: live.getAttribute("hx-swap") || "innerHTML",
            });
        }
    });
})();

// A refusal shown at its order: brought into view, and the
// board's refresh waits long enough for it to be read.
let refusalShownAt = 0;
document.body.addEventListener("htmx:afterSettle", () => {
    const line = document.querySelector("[data-refusal]");
    if (line && !line.dataset.shown) {
        line.dataset.shown = "";
        refusalShownAt = Date.now();
        line.scrollIntoView({ block: "center" });
    }
});

// Order card Rail: an open Details block survives the board's
// poll and its own action swaps. The open keys (and a focused
// summary) are read just before the swap and put back on the
// fresh markup, so a card stays as staff left it.
(() => {
    let openKeys = null;
    let focusKey = null;
    document.body.addEventListener("htmx:beforeSwap", () => {
        openKeys = new Set();
        document.querySelectorAll("details[data-keep-open][open]").forEach((details) => {
            openKeys.add(details.getAttribute("data-keep-open"));
        });
        const active = document.activeElement;
        const summary = active && active.closest ? active.closest("details[data-keep-open] > summary") : null;
        focusKey = summary && active === summary ? summary.parentElement.getAttribute("data-keep-open") : null;
    });
    document.body.addEventListener("htmx:afterSwap", () => {
        if (!openKeys) {
            return;
        }
        document.querySelectorAll("details[data-keep-open]").forEach((details) => {
            if (openKeys.has(details.getAttribute("data-keep-open"))) {
                details.open = true;
            }
        });
        if (focusKey) {
            const details = document.querySelector('details[data-keep-open="' + CSS.escape(focusKey) + '"]');
            const summary = details ? details.querySelector(":scope > summary") : null;
            if (summary) {
                summary.focus({ preventScroll: true });
            }
        }
        openKeys = null;
        focusKey = null;
    });
})();

// UX-C5: keyboard and scanner on counter entry only (W4-R4,
// UQ4-8). "/" opens search; ↓/↑ move a highlight over the
// visible tiles; Enter acts on it exactly as a tap; a code
// that a tile carries as its barcode acts on that tile; an
// unknown code says so and stays in search; a sold-out item
// is never added by a scan; F9 presses the slip's main
// button. A scanner is a burst of keys ending in Enter: one
// typed while focus is outside any field is caught too.
(() => {
    const grid = document.querySelector("[data-pos-grid]");
    const input = document.querySelector("[data-pos-search]");
    const searchButton = document.querySelector("[data-pos-mode='search']");
    if (!grid || !input) {
        return;
    }
    let highlighted = null;
    const editable = (el) => el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName));
    const sheetOpen = () => {
        const sheet = document.getElementById("item-sheet");
        return (sheet && sheet.children.length > 0) || document.querySelector("dialog[open]");
    };
    const flash = (message) => {
        const box = document.getElementById("hx-flash");
        if (!box) {
            return;
        }
        box.innerHTML = "";
        const p = document.createElement("p");
        p.className = "admin-flash";
        p.setAttribute("role", "status");
        p.textContent = message;
        box.appendChild(p);
    };
    const tiles = () => Array.from(grid.querySelectorAll("[data-pos-panel] [data-name]"))
        .filter((el) => !el.hidden && el.offsetParent !== null);
    const setHighlight = (el) => {
        if (highlighted) {
            highlighted.classList.remove("is-key-highlight");
            highlighted.removeAttribute("aria-current");
        }
        highlighted = el;
        if (el) {
            el.classList.add("is-key-highlight");
            el.setAttribute("aria-current", "true");
            el.scrollIntoView({ block: "nearest" });
        }
    };
    // Acts on a tile as a tap would: a plain item posts its
    // add, an option item opens its sheet, a sold-out or
    // unavailable tile is never added.
    const act = (tile) => {
        if (tile.classList.contains("is-soldout")) {
            flash(fillSlot(input.dataset.textSoldOut || "{}", tile.getAttribute("data-name")));
            return false;
        }
        const target = tile.matches("form") ? tile.querySelector("button[type=submit]") : tile;
        if (target) {
            target.click();
        }
        return true;
    };
    const clearSearch = () => {
        input.value = "";
        input.dispatchEvent(new Event("input", { bubbles: true }));
        setHighlight(null);
        input.focus();
    };
    const byBarcode = (code) => grid.querySelector("[data-pos-panel] [data-barcode='" + CSS.escape(code) + "']");
    const scan = (code) => {
        const tile = byBarcode(code);
        if (!tile) {
            flash(fillSlot(input.dataset.textNotFound || "{}", code));
            input.focus();
            input.select();
            return;
        }
        act(tile);
        clearSearch();
    };
    const openSearch = () => {
        if (searchButton && input.closest("[hidden]")) {
            searchButton.click();
        }
        input.focus();
        input.select();
    };
    input.addEventListener("input", () => setHighlight(null));
    input.addEventListener("keydown", (event) => {
        if (event.key === "ArrowDown" || event.key === "ArrowUp") {
            const list = tiles();
            if (!list.length) {
                return;
            }
            event.preventDefault();
            const at = list.indexOf(highlighted);
            const next = event.key === "ArrowDown" ? Math.min(at + 1, list.length - 1) : Math.max(at - 1, 0);
            setHighlight(list[at === -1 ? 0 : next]);
            return;
        }
        if (event.key !== "Enter") {
            return;
        }
        event.preventDefault();
        const value = input.value.trim();
        if (value && byBarcode(value)) {
            scan(value);
            return;
        }
        if (highlighted && document.contains(highlighted)) {
            if (act(highlighted)) {
                clearSearch();
            }
            return;
        }
        const list = tiles();
        if (value && list.length === 1) {
            if (act(list[0])) {
                clearSearch();
            }
            return;
        }
        if (value && list.length === 0) {
            scan(value);
        }
    });
    // A scanner burst while focus is outside any field.
    let burst = "";
    let last = 0;
    document.addEventListener("keydown", (event) => {
        if (event.key === "F9") {
            event.preventDefault();
            if (sheetOpen()) {
                return;
            }
            const main = document.querySelector("#pos-actionbar .pos-btn-primary");
            if (main && !main.disabled) {
                main.click();
            }
            return;
        }
        if (editable(document.activeElement) || event.ctrlKey || event.metaKey || event.altKey || sheetOpen()) {
            burst = "";
            return;
        }
        if (event.key === "/") {
            event.preventDefault();
            burst = "";
            openSearch();
            return;
        }
        const now = Date.now();
        if (event.key === "Enter") {
            if (burst.length >= 4) {
                event.preventDefault();
                const code = burst;
                burst = "";
                openSearch();
                input.value = "";
                scan(code);
            }
            burst = "";
            return;
        }
        if (event.key.length === 1) {
            burst = now - last < 60 ? burst + event.key : event.key;
            last = now;
        }
    });
})();

// UX-M5: the item page's guest preview follows the form as
// it is typed: name, description and price, Japanese and
// English side by side (an empty English field falls back to
// the Japanese, as the guest menu does). Shown on wide screens
// only; the form itself is the truth.
(() => {
    const preview = document.querySelector("[data-item-preview]");
    const region = document.getElementById("item-form-region");
    if (!preview || !region) {
        return;
    }
    const symbol = preview.dataset.yenSymbol || "¥";
    const yen = (raw) => {
        const digits = String(raw || "").replace(/[^0-9]/g, "");
        if (!digits) {
            return "";
        }
        const grouped = Number(digits).toLocaleString("en-US");
        return symbol === "円" ? grouped + "円" : symbol + grouped;
    };
    const field = (name) => region.querySelector("[name='" + name + "']");
    const value = (name) => {
        const el = field(name);
        return el ? el.value.trim() : "";
    };
    const render = () => {
        preview.querySelectorAll("[data-preview-from]").forEach((el) => {
            const own = value(el.dataset.previewFrom);
            const text = own || (el.dataset.previewFallback ? value(el.dataset.previewFallback) : "");
            el.textContent = text;
            if (el.hasAttribute("data-preview-desc")) {
                el.hidden = text === "";
            }
        });
        preview.querySelectorAll("[data-preview-price]").forEach((el) => {
            el.textContent = yen(value("price_yen"));
        });
        const sold = field("is_sold_out");
        preview.querySelectorAll("[data-preview-soldout]").forEach((el) => {
            el.hidden = !(sold && sold.checked);
        });
        // The ticked allergen and dietary tags, as the guest
        // card draws them (icons), and "Allergens: ask staff"
        // while the allergens are not confirmed.
        const ticked = Array.from(region.querySelectorAll("input[type=checkbox][name^='tag_']:checked"));
        preview.querySelectorAll("[data-preview-tags]").forEach((box) => {
            box.replaceChildren(...ticked.map((input) => {
                const code = input.name.slice(4);
                const chip = document.createElement("span");
                chip.className = "item-preview-tag";
                chip.setAttribute("role", "img");
                const label = (input.closest("label") ? input.closest("label").textContent : code).trim();
                chip.setAttribute("aria-label", label);
                chip.title = label;
                const icon = document.createElement("span");
                icon.className = "tag-icon tag-" + code;
                chip.appendChild(icon);
                return chip;
            }));
            box.hidden = ticked.length === 0;
        });
        const confirmed = field("allergens_checked");
        preview.querySelectorAll("[data-preview-ask]").forEach((el) => {
            el.hidden = !confirmed || confirmed.checked;
        });
    };
    region.addEventListener("input", render);
    region.addEventListener("change", render);
    document.body.addEventListener("htmx:afterSwap", (event) => {
        if (event.target === region || region.contains(event.target)) {
            render();
        }
    });
    render();
})();

// UX-C8: the slip's Undo toast lives for its window, then
// leaves (the server refuses an Undo after it anyway). A new
// removal's toast replaces the old one and restarts the clock.
(() => {
    let timer = null;
    const arm = () => {
        const toast = document.querySelector("#pos-undo [data-undo-toast]");
        if (!toast || toast.dataset.armed) {
            return;
        }
        toast.dataset.armed = "1";
        window.clearTimeout(timer);
        const ms = parseInt(toast.dataset.undoMs || "5000", 10);
        timer = window.setTimeout(() => {
            const slot = document.getElementById("pos-undo");
            if (slot && slot.contains(toast)) {
                slot.innerHTML = "";
            }
        }, ms);
    };
    document.body.addEventListener("htmx:oobAfterSwap", arm);
    document.body.addEventListener("htmx:afterSwap", arm);
})();

// Item sheet: backdrop click and Escape close it (the sheet
// is an overlay; the slip underneath never moved).
document.addEventListener("click", (event) => {
    if (event.target.classList && event.target.classList.contains("item-sheet-backdrop")) {
        event.target.remove();
    }
    const closer = event.target.closest ? event.target.closest("[data-sheet-close]") : null;
    if (closer) {
        const sheet = document.getElementById("item-sheet");
        if (sheet) {
            sheet.innerHTML = "";
        }
    }
});
document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
        const sheet = document.getElementById("item-sheet");
        if (sheet) {
            sheet.innerHTML = "";
        }
    }
});

// Change-due readout for swapped-in payment forms (billing
// detail fragments, service pickup rows): delegated on input,
// display only — the server computes the authoritative change
// when the payment is recorded.
document.addEventListener("input", (event) => {
    const target = event.target;
    if (!target.matches || !target.matches("[name='tendered_yen'], [name='amount_yen']")) {
        return;
    }
    const form = target.closest(".counter-payment-form, .service-pickup-form");
    if (!form || form.hasAttribute("data-pay-panel")) {
        return;
    }
    const tendered = form.querySelector("[name='tendered_yen']");
    if (!tendered) {
        return;
    }
    const readout = form.querySelector("[data-change-readout]");
    const amount = form.querySelector("[data-change-amount]");
    if (!readout || !amount) {
        return;
    }
    const prefix = readout.querySelector("[data-change-prefix]");
    const method = form.querySelector("[name='method']");
    const tenderedYen = yenValue(tendered);
    const change = tenderedYen - counterCollectYen(form);
    if ((method && method.value !== "cash") || Number.isNaN(tenderedYen) || change < 0) {
        readout.hidden = true;
        return;
    }
    if (change > 0) {
        if (prefix) {
            prefix.hidden = false;
        }
        amount.textContent = "\uFFE5" + change.toLocaleString("en-US");
    } else {
        // Exact payment: the localised no-change line.
        if (prefix) {
            prefix.hidden = true;
        }
        amount.textContent = readout.dataset.noChangeText || "";
    }
    readout.hidden = false;
});



// Categories sheet: up/down order buttons swap the two
// rows' order values and move the row, and the delete
// button asks with the category's name before ticking
// its (hidden) delete box: the sheet's own save applies
// it. The bulk-save endpoint stays the one writer.
document.addEventListener("click", (event) => {
    const move = event.target.closest ? event.target.closest("[data-cat-move]") : null;
    if (move) {
        const row = move.closest("tr");
        const other = parseInt(move.dataset.catMove, 10) < 0
            ? row.previousElementSibling
            : row.nextElementSibling;
        // The system bucket (未設定) is pinned last: a move
        // never swaps with it, so the last real row's down
        // and the first row's up are no-ops.
        if (!row || !other || other.classList.contains("cat-row-system")) {
            return;
        }
        const mine = row.querySelector('input[name$="_order"]');
        const theirs = other.querySelector('input[name$="_order"]');
        if (mine && theirs) {
            const swap = mine.value;
            mine.value = theirs.value;
            theirs.value = swap;
            mine.dispatchEvent(new Event("change", { bubbles: true }));
        }
        if (parseInt(move.dataset.catMove, 10) < 0) {
            row.parentElement.insertBefore(row, other);
        } else {
            row.parentElement.insertBefore(other, row);
        }
        return;
    }
    const del = event.target.closest ? event.target.closest("[data-cat-delete]") : null;
    if (del) {
        const row = del.closest("tr");
        const nameInput = row ? row.querySelector('input[name$="_name"]') : null;
        const box = row ? row.querySelector('input[name$="_delete"]') : null;
        const form = del.closest("form");
        if (!row || !box || !form) {
            return;
        }
        const name = nameInput ? nameInput.value : "";
        const apply = () => markCategoryRow(row, box, true);
        if (!confirmSheet) {
            apply();
            return;
        }
        confirmSheet.open({
            title: fillSlot(del.dataset.confirmTemplate, name),
            detail: del.dataset.confirmDetail || "",
            action: del.dataset.confirmAction || "",
            danger: true,
        }, del, apply);
        return;
    }
    const undo = event.target.closest ? event.target.closest("[data-cat-undelete]") : null;
    if (undo) {
        const row = undo.closest("tr");
        const box = row ? row.querySelector('input[name$="_delete"]') : null;
        if (box) {
            markCategoryRow(row, box, false);
        }
    }
});

// A category row marked for deletion says so and offers the
// way back; nothing is deleted before the sheet is saved.
function markCategoryRow(row, box, marked) {
    box.checked = marked;
    row.classList.toggle("is-delete-marked", marked);
    row.querySelectorAll("[data-cat-delete]").forEach((el) => { el.hidden = marked; });
    row.querySelectorAll("[data-cat-delete-pending]").forEach((el) => { el.hidden = !marked; });
    box.dispatchEvent(new Event("change", { bubbles: true }));
    const next = row.querySelector(marked ? "[data-cat-undelete]" : "[data-cat-delete]");
    if (next) {
        next.focus();
    }
}

// Items list Photos toggle: thumbnails stay hidden
// until asked (the rush-hour list is text-first).
document.addEventListener("click", (event) => {
    const button = event.target.closest ? event.target.closest("[data-photos-toggle]") : null;
    if (!button) {
        return;
    }
    const region = document.getElementById("items-rows");
    if (!region) {
        return;
    }
    const on = region.classList.toggle("show-photos");
    button.setAttribute("aria-pressed", on ? "true" : "false");
});

// Closing count: live counted / difference readout while
// the operator counts the drawer (denomination counts, or
// the single counted total when typed). Display only —
// the server computes the recorded difference at
// check/close.
document.addEventListener("input", (event) => {
    const form = event.target.closest ? event.target.closest("#closing-form") : null;
    if (!form) {
        return;
    }
    const expected = parseInt(form.dataset.expectedYen || "0", 10);
    const totalField = form.querySelector('input[name="counted_total"]');
    let counted = null;
    if (totalField && totalField.value.trim() !== "") {
        const v = parseInt(totalField.value.replace(/,/g, ""), 10);
        if (!Number.isNaN(v)) {
            counted = v;
        }
    } else {
        let sum = 0;
        let any = false;
        form.querySelectorAll('input[name^="count_"]').forEach((input) => {
            const denom = parseInt(input.name.slice(6), 10);
            const n = parseInt((input.value || "").replace(/,/g, ""), 10);
            if (!Number.isNaN(denom) && !Number.isNaN(n)) {
                sum += denom * n;
                any = true;
            }
        });
        if (any) {
            counted = sum;
        }
    }
    const box = document.getElementById("closing-diff");
    if (!box) {
        return;
    }
    if (counted === null) {
        box.hidden = true;
        return;
    }
    box.hidden = false;
    box.querySelector("[data-counted-amount]").textContent =
        "\uFFE5" + counted.toLocaleString("en-US");
    const diff = counted - expected;
    box.querySelector("[data-diff-amount]").textContent =
        (diff < 0 ? "-" : "") + "\uFFE5" + Math.abs(diff).toLocaleString("en-US");
});

// UX-M4: the day-end's step 3 ("Count the drawer") reads
// done once any count is typed; re-read after the X-check's
// answer redraws the step row. Display only: the server
// decides whether a close may go ahead (W4-R8).
const syncClosingCountStep = () => {
    const step = document.querySelector('[data-closing-step="count"]');
    const form = document.getElementById("closing-form");
    if (!step || !form) {
        return;
    }
    const counted = Array.from(form.querySelectorAll('input[name="counted_total"], input[name^="count_"]'))
        .some((input) => input.value.trim() !== "");
    step.classList.toggle("is-done", counted);
    const state = step.querySelector("[data-closing-step-state]");
    if (state) {
        state.textContent = counted ? step.dataset.textDone : step.dataset.textTodo;
    }
};
document.addEventListener("input", (event) => {
    if (event.target.closest && event.target.closest("#closing-form")) {
        syncClosingCountStep();
    }
});
document.body.addEventListener("htmx:oobAfterSwap", syncClosingCountStep);
document.addEventListener("DOMContentLoaded", syncClosingCountStep);
syncClosingCountStep();

// Item sheet: quantity steppers and the live total. The
// total is display only — (base + chosen option deltas)
// x quantity, from figures the server printed on the
// sheet; the add itself is priced by the server.
document.addEventListener("click", (event) => {
    const button = event.target.closest ? event.target.closest("[data-sheet-form] [data-step]") : null;
    if (!button) {
        return;
    }
    const stepper = button.closest(".qty-stepper");
    const input = stepper ? stepper.querySelector(".qty-input") : null;
    if (!input) {
        return;
    }
    const step = parseInt(button.getAttribute("data-step"), 10) || 0;
    const next = Math.min(20, Math.max(1, (parseInt(input.value, 10) || 1) + step));
    input.value = String(next);
    input.dispatchEvent(new Event("input", { bubbles: true }));
});
document.addEventListener("input", (event) => {
    const form = event.target.closest ? event.target.closest("[data-sheet-form]") : null;
    if (!form) {
        return;
    }
    const total = form.querySelector("[data-sheet-total]");
    if (!total) {
        return;
    }
    let unit = parseInt(form.getAttribute("data-base-yen") || "0", 10) || 0;
    form.querySelectorAll("input[data-delta-yen]:checked").forEach((input) => {
        unit += parseInt(input.getAttribute("data-delta-yen") || "0", 10) || 0;
    });
    const qtyInput = form.querySelector("[name='quantity']");
    const qty = Math.max(1, parseInt(qtyInput ? qtyInput.value : "1", 10) || 1);
    total.textContent = "\uFFE5" + (unit * qty).toLocaleString("en-US");
});
document.addEventListener("change", (event) => {
    const form = event.target.closest ? event.target.closest("[data-sheet-form]") : null;
    if (form) {
        form.dispatchEvent(new Event("input", { bubbles: true }));
    }
});

// ------------------------------------------------------------------
// Billing floor tiles: a long-press (about half a
// second, touch or mouse) on a tile enters rearrange
// mode. In the mode, tiles drag to reorder and the
// Done button saves the order to the server, so the
// arrangement is the branch's floor on every device.
// Outside the mode a tile is a plain link into its
// bill: the press timer cancels on any real movement,
// so scrolling the grid or tapping through can never
// start a drag by accident.
// ------------------------------------------------------------------
(() => {
    let pressTimer = null;
    let pressTile = null;
    let pressStart = null;
    let suppressClick = false;
    let dragTile = null;

    function grid() {
        return document.querySelector("[data-tile-grid]");
    }

    function inMode() {
        const g = grid();
        return Boolean(g && g.classList.contains("is-rearranging"));
    }

    function cancelPress() {
        if (pressTimer) {
            window.clearTimeout(pressTimer);
            pressTimer = null;
        }
        if (pressTile) {
            pressTile.classList.remove("is-pressing");
        }
        pressTile = null;
        pressStart = null;
    }

    function enterMode() {
        const g = grid();
        if (!g) {
            return;
        }
        g.classList.add("is-rearranging");
        const bar = document.querySelector("[data-rearrange-bar]");
        if (bar) {
            bar.hidden = false;
        }
        if (navigator.vibrate) {
            try {
                navigator.vibrate(30);
            } catch (error) {
                // Vibration is a nicety, never a requirement.
            }
        }
        suppressClick = true;
        window.setTimeout(() => {
            suppressClick = false;
        }, 800);
    }

    function exitMode() {
        const g = grid();
        if (g) {
            g.classList.remove("is-rearranging");
        }
        const bar = document.querySelector("[data-rearrange-bar]");
        if (bar) {
            bar.hidden = true;
        }
        const err = document.querySelector("[data-rearrange-error]");
        if (err) {
            err.hidden = true;
        }
    }

    function dragMove(event) {
        if (!dragTile) {
            return;
        }
        const g = grid();
        if (!g) {
            return;
        }
        const target = document.elementFromPoint(event.clientX, event.clientY);
        const over = target && target.closest ? target.closest("[data-table-id]") : null;
        if (!over || over === dragTile || !g.contains(over)) {
            return;
        }
        const children = Array.from(g.children);
        if (children.indexOf(dragTile) < children.indexOf(over)) {
            over.after(dragTile);
        } else {
            over.before(dragTile);
        }
    }

    function dragEnd() {
        if (dragTile) {
            dragTile.classList.remove("is-dragging");
            dragTile = null;
        }
    }

    document.addEventListener("pointerdown", (event) => {
        const tile = event.target.closest ? event.target.closest("[data-table-id]") : null;
        if (!tile) {
            return;
        }
        const g = grid();
        if (!g || !g.contains(tile)) {
            return;
        }
        if (inMode()) {
            dragTile = tile;
            tile.classList.add("is-dragging");
            try {
                tile.setPointerCapture(event.pointerId);
            } catch (error) {
                // Capture is an aid; the document listeners still track the drag.
            }
            event.preventDefault();
            return;
        }
        pressTile = tile;
        pressStart = { x: event.clientX, y: event.clientY };
        tile.classList.add("is-pressing");
        pressTimer = window.setTimeout(() => {
            pressTimer = null;
            if (pressTile) {
                pressTile.classList.remove("is-pressing");
            }
            pressTile = null;
            pressStart = null;
            enterMode();
        }, 500);
    });

    document.addEventListener("pointermove", (event) => {
        if (pressTimer && pressStart) {
            const dx = event.clientX - pressStart.x;
            const dy = event.clientY - pressStart.y;
            if (dx * dx + dy * dy > 100) {
                cancelPress();
            }
        }
        dragMove(event);
    });

    document.addEventListener("pointerup", () => {
        cancelPress();
        dragEnd();
    });

    document.addEventListener("pointercancel", () => {
        cancelPress();
        dragEnd();
    });

    document.addEventListener("click", (event) => {
        if (suppressClick) {
            suppressClick = false;
            event.preventDefault();
            event.stopPropagation();
            return;
        }
        if (inMode() && event.target.closest && event.target.closest("[data-table-id]")) {
            event.preventDefault();
        }
    }, true);

    document.addEventListener("click", async (event) => {
        const done = event.target.closest ? event.target.closest("[data-rearrange-done]") : null;
        if (!done) {
            return;
        }
        const g = grid();
        if (!g) {
            return;
        }
        const ids = Array.from(g.querySelectorAll("[data-table-id]"))
            .map((el) => el.getAttribute("data-table-id"));
        const tokenInput = document.querySelector('input[name="csrf_token"]');
        done.disabled = true;
        try {
            const body = new URLSearchParams();
            body.set("order", ids.join(","));
            const response = await fetch(g.getAttribute("data-reorder-url"), {
                method: "POST",
                headers: {
                    "x-csrf-token": tokenInput ? tokenInput.value : "",
                    "content-type": "application/x-www-form-urlencoded",
                },
                body: body.toString(),
            });
            if (!response.ok) {
                throw new Error("save failed");
            }
            exitMode();
        } catch (error) {
            const err = document.querySelector("[data-rearrange-error]");
            if (err) {
                err.textContent = g.getAttribute("data-rearrange-failed") || "Could not save the tile order.";
                err.hidden = false;
            }
        } finally {
            done.disabled = false;
        }
    });
})();

// ------------------------------------------------------------------
// Styled select: mirrors a native select with the
// design system's own dropdown (button + listbox).
// The native element stays in the form and remains
// the submitted value and the no-JS fallback; picking
// an option sets its value and fires input + change,
// so every existing handler (inline onchange, the
// branch slip warning, the payment change readout,
// htmx change triggers) sees an ordinary edit.
// ------------------------------------------------------------------
(() => {
    function enhanceStyledSelect(select) {
        if (select.dataset.styledReady || select.closest("[data-combobox]")) {
            return;
        }
        select.dataset.styledReady = "1";
        const wrap = document.createElement("span");
        wrap.className = "styled-select";
        select.parentNode.insertBefore(wrap, select);
        wrap.appendChild(select);
        select.classList.add("styled-select-native");

        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "styled-select-btn";
        btn.setAttribute("aria-haspopup", "listbox");
        btn.setAttribute("aria-expanded", "false");
        const label = document.createElement("span");
        label.className = "styled-select-label";
        const chevron = document.createElement("span");
        chevron.className = "styled-select-chevron";
        chevron.setAttribute("aria-hidden", "true");
        chevron.textContent = "\u25BE";
        btn.appendChild(label);
        btn.appendChild(chevron);

        const panel = document.createElement("span");
        panel.className = "styled-select-panel";
        panel.setAttribute("role", "listbox");
        panel.hidden = true;

        wrap.appendChild(btn);
        wrap.appendChild(panel);

        let activeIndex = -1;

        function syncLabel() {
            const opt = select.options[select.selectedIndex];
            label.textContent = opt ? opt.textContent : "";
        }

        function buildOptions() {
            panel.innerHTML = "";
            if (select.options.length > 8) {
                const filterWrap = document.createElement("span");
                filterWrap.className = "styled-select-filter";
                const filter = document.createElement("input");
                filter.type = "text";
                filter.className = "styled-select-filter-input";
                filter.setAttribute("aria-label", document.body.dataset.textFilterOptions || "Filter options");
                filter.setAttribute("autocomplete", "off");
                filter.addEventListener("input", () => {
                    const q = filter.value.trim().toLowerCase();
                    panel.querySelectorAll(".styled-select-option").forEach((row) => {
                        row.style.display = !q || row.textContent.toLowerCase().includes(q) ? "" : "none";
                    });
                });
                filterWrap.appendChild(filter);
                panel.appendChild(filterWrap);
            }
            Array.from(select.options).forEach((opt, index) => {
                const row = document.createElement("span");
                row.className = "styled-select-option";
                row.setAttribute("role", "option");
                row.setAttribute("aria-selected", index === select.selectedIndex ? "true" : "false");
                row.tabIndex = -1;
                row.textContent = opt.textContent;
                row.addEventListener("click", (event) => {
                    event.preventDefault();
                    event.stopPropagation();
                    pick(index, true);
                });
                row.addEventListener("mousemove", () => setActive(index, false));
                panel.appendChild(row);
            });
        }

        function optionRows() {
            return Array.from(panel.querySelectorAll(".styled-select-option"));
        }

        function setActive(index, focus) {
            activeIndex = index;
            const rows = optionRows();
            rows.forEach((row, i) => {
                row.classList.toggle("is-active", i === index);
            });
            if (focus && rows[index]) {
                rows[index].focus();
            }
        }

        function openPanel() {
            document.querySelectorAll(".styled-select-panel").forEach((other) => {
                if (other !== panel) {
                    other.hidden = true;
                }
            });
            buildOptions();
            syncLabel();
            panel.hidden = false;
            btn.setAttribute("aria-expanded", "true");
            panel.classList.remove("is-flipped");
            panel.style.left = "";
            let rect = panel.getBoundingClientRect();
            if (rect.right > window.innerWidth - 8) {
                panel.classList.add("is-flipped");
                rect = panel.getBoundingClientRect();
                if (rect.left < 8) {
                    // Right-aligning still leaves the
                    // viewport (a wide panel on a narrow
                    // screen): pin the panel's left edge
                    // to the viewport margin instead.
                    panel.classList.remove("is-flipped");
                    const wrapRect = wrap.getBoundingClientRect();
                    panel.style.left = (8 - wrapRect.left) + "px";
                }
            }
            setActive(select.selectedIndex >= 0 ? select.selectedIndex : 0, false);
        }

        function closePanel() {
            panel.hidden = true;
            btn.setAttribute("aria-expanded", "false");
        }

        function pick(index, refocus) {
            const opt = select.options[index];
            if (!opt) {
                closePanel();
                return;
            }
            const changed = select.selectedIndex !== index;
            select.selectedIndex = index;
            syncLabel();
            closePanel();
            if (changed) {
                select.dispatchEvent(new Event("input", { bubbles: true }));
                select.dispatchEvent(new Event("change", { bubbles: true }));
            }
            if (refocus) {
                btn.focus();
            }
        }

        btn.addEventListener("click", () => {
            if (panel.hidden) {
                openPanel();
            } else {
                closePanel();
            }
        });
        btn.addEventListener("keydown", (event) => {
            if (event.key === "ArrowDown" || event.key === "ArrowUp" || event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                if (panel.hidden) {
                    openPanel();
                    setActive(select.selectedIndex >= 0 ? select.selectedIndex : 0, true);
                }
            }
        });
        panel.addEventListener("keydown", (event) => {
            if (event.target.classList && event.target.classList.contains("styled-select-filter-input")
                && !["ArrowDown", "ArrowUp", "Enter", "Escape"].includes(event.key)) {
                return;
            }
            const count = select.options.length;
            if (event.key === "ArrowDown") {
                event.preventDefault();
                setActive(Math.min(activeIndex + 1, count - 1), true);
            } else if (event.key === "ArrowUp") {
                event.preventDefault();
                setActive(Math.max(activeIndex - 1, 0), true);
            } else if (event.key === "Home") {
                event.preventDefault();
                setActive(0, true);
            } else if (event.key === "End") {
                event.preventDefault();
                setActive(count - 1, true);
            } else if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                if (activeIndex >= 0) {
                    pick(activeIndex, true);
                }
            } else if (event.key === "Escape") {
                event.preventDefault();
                closePanel();
                btn.focus();
            } else if (event.key === "Tab") {
                closePanel();
            }
        });
        panel.addEventListener("mousedown", (event) => {
            if (event.target.closest(".styled-select-filter")) {
                return;
            }
            event.preventDefault();
        });
        document.addEventListener("pointerdown", (event) => {
            if (!panel.hidden && !wrap.contains(event.target)) {
                closePanel();
            }
        });
        select.addEventListener("change", syncLabel);
        syncLabel();
    }

    function enhanceAll(root) {
        (root || document).querySelectorAll("select[data-styled-select]").forEach(enhanceStyledSelect);
    }

    document.addEventListener("keydown", (event) => {
        if (event.key !== "Escape") {
            return;
        }
        document.querySelectorAll(".styled-select-panel").forEach((panel) => {
            panel.hidden = true;
        });
        document.querySelectorAll(".styled-select-btn").forEach((btn) => {
            btn.setAttribute("aria-expanded", "false");
        });
    });

    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", () => enhanceAll());
    } else {
        enhanceAll();
    }
    document.body.addEventListener("htmx:afterSwap", (event) => {
        enhanceAll(event.target);
    });
})();

// A panel an action just produced (a table's new QR code)
// comes into view with the focus on it: the button that made
// it can sit far below, at the end of a long list.
(() => {
    const show = (event) => {
        const root = event.detail && event.detail.target ? event.detail.target : event.target;
        const panel = root && root.querySelector ? root.querySelector("[data-focus-panel]") : null;
        if (!panel || panel.dataset.focusDone) {
            return;
        }
        panel.dataset.focusDone = "1";
        // After the swap has settled, so that the restored
        // focus of the pressed button does not win.
        setTimeout(() => {
            panel.scrollIntoView({ block: "start" });
            panel.focus({ preventScroll: true });
        }, 60);
    };
    document.body.addEventListener("htmx:oobAfterSwap", show);
    document.body.addEventListener("htmx:afterSwap", show);
})();

// Bill discount auto-apply (2026-12-04): the discount
// block has no Save button - edits debounce for 1.8s
// after the last keystroke or kind change, then submit
// through the form's own hx contract into #bill-body.
// Guards: a chosen kind with an EMPTY value never
// submits (no unprompted error flash, totals unmoved);
// clearing stays the blank-kind submit and fires only
// when a discount is actually applied; while a submit
// is in flight the block's fields disable and further
// fires drop. Delegated listeners, so the wiring
// survives the #bill-body fragment swap.
let billDiscountTimer = null;
let billDiscountInFlight = false;

function billDiscountSubmittable(form) {
    const kind = form.querySelector('[name="kind"]');
    const value = form.querySelector('[name="value"]');
    if (!kind || !value) return false;
    if (kind.value !== "") return value.value.trim() !== "";
    return form.dataset.hasDiscount === "1";
}

function scheduleBillDiscount(form) {
    window.clearTimeout(billDiscountTimer);
    billDiscountTimer = window.setTimeout(() => {
        if (!form.isConnected || billDiscountInFlight) return;
        if (billDiscountSubmittable(form)) form.requestSubmit();
    }, 1800);
}

document.addEventListener("input", (event) => {
    const form = event.target.closest
        ? event.target.closest(".bill-discount-form")
        : null;
    if (form) scheduleBillDiscount(form);
});
document.addEventListener("change", (event) => {
    const form = event.target.closest
        ? event.target.closest(".bill-discount-form")
        : null;
    if (form) scheduleBillDiscount(form);
});
document.body.addEventListener("htmx:beforeRequest", (event) => {
    const form = event.target.closest
        ? event.target.closest(".bill-discount-form")
        : null;
    if (form) {
        billDiscountInFlight = true;
        form.querySelectorAll("input, select, button").forEach((el) => {
            el.disabled = true;
        });
    }
});
document.body.addEventListener("htmx:afterRequest", (event) => {
    // htmx dispatches afterRequest on the SWAP TARGET
    // (#bill-body), not the issuing form, so match via
    // detail.elt (the form) or a form inside the target.
    const elt = event.detail && event.detail.elt;
    if (
        (elt && elt.closest && elt.closest(".bill-discount-form")) ||
        (event.target.querySelector &&
            event.target.querySelector(".bill-discount-form"))
    ) {
        billDiscountInFlight = false;
    }
    // A refused discount leaves the form on the page: its
    // fields open again with what was typed, and an action
    // waiting for it is dropped, since the bill is not what
    // the person meant yet.
    const form = elt && elt.closest ? elt.closest(".bill-discount-form") : null;
    if (!form) return;
    const answer = event.detail.xhr ? event.detail.xhr.responseText || "" : "";
    if (!event.detail.successful || answer.includes("form-error")) {
        heldForDiscount = null;
    }
    if (form.isConnected) {
        form.querySelectorAll("input, select, button").forEach((el) => {
            el.disabled = false;
        });
        const value = form.querySelector('[name="value"]');
        // Back to the field, unless the person has moved on
        // to another one meanwhile.
        if (value && document.activeElement === document.body) value.focus();
    }
});

// An action on the bill (start, pay, send to the terminal,
// close) while a typed discount has not been applied yet:
// the discount is sent first and the action is repeated on
// the redrawn bill, with the method and the cash as entered.
// Without this the redraw would drop the discount and the
// guest would pay the full price.
let heldForDiscount = null;

function billDiscountUnsaved(form) {
    const kind = form.querySelector('[name="kind"]');
    const value = form.querySelector('[name="value"]');
    const label = form.querySelector('[name="label"]');
    if (!kind || !value) return false;
    const saved = Array.from(kind.options).find((option) => option.defaultSelected);
    if (kind.value !== (saved ? saved.value : "")) return true;
    if (value.value.trim() !== value.defaultValue.trim()) return true;
    return !!label && kind.value !== "" && label.value.trim() !== label.defaultValue.trim();
}

function holdForDiscount(form) {
    const step = form.dataset ? form.dataset.afterDiscount : "";
    const discount = step ? document.querySelector("#bill-body .bill-discount-form") : null;
    if (!discount || !(billDiscountInFlight || billDiscountUnsaved(discount))) {
        return false;
    }
    window.clearTimeout(billDiscountTimer);
    const read = (name) => {
        const field = form.querySelector(`[name="${name}"]`);
        return field ? field.value : "";
    };
    const part = read("amount_yen");
    heldForDiscount = {
        step,
        method: read("method"),
        tendered: read("tendered_yen"),
        // The whole balance follows the discount; a part that
        // was typed stays.
        part: yenDigits(part) !== form.dataset.collectYen ? part : "",
    };
    if (!billDiscountInFlight) discount.requestSubmit();
    return true;
}

document.body.addEventListener("htmx:afterSettle", (event) => {
    const held = heldForDiscount;
    if (!held || !event.target || event.target.id !== "bill-body") return;
    heldForDiscount = null;
    const form = event.target.querySelector(`[data-after-discount="${held.step}"]`);
    if (!form) return;
    const fill = (name, value) => {
        const field = form.querySelector(`[name="${name}"]`);
        if (!field || !value) return;
        field.value = value;
        const type = field.tagName === "SELECT" ? "change" : "input";
        field.dispatchEvent(new Event(type, { bubbles: true }));
    };
    if (held.step === "pay") {
        fill("method", held.method);
        fill("tendered_yen", held.tendered);
    }
    if (held.step === "pay" || held.step === "square") {
        fill("amount_yen", held.part);
    }
    // After the panel has worked out whether the cash is
    // enough: a button it switched off is not pressed.
    window.setTimeout(() => {
        const submit = form.querySelector("button[type=submit]");
        if (form.isConnected && submit && !submit.disabled) form.requestSubmit(submit);
    }, 0);
});

// The server's own check of the same thing: a payment sent
// while a discount is still unapplied carries it, and is
// refused.
document.body.addEventListener("htmx:configRequest", (event) => {
    const elt = event.detail.elt;
    const step = elt && elt.dataset ? elt.dataset.afterDiscount : "";
    const discount = step ? document.querySelector("#bill-body .bill-discount-form") : null;
    if (!discount || step === "start" || !billDiscountUnsaved(discount)) return;
    event.detail.parameters.unsaved_discount_kind = discount.querySelector('[name="kind"]').value;
    event.detail.parameters.unsaved_discount_value = discount.querySelector('[name="value"]').value;
});

// A recorded float, cash in or cash out empties its form; a
// refused one keeps what was typed.
document.body.addEventListener("cash-recorded", (event) => {
    if (event.target && event.target.tagName === "FORM") {
        event.target.reset();
    }
});


// Cash in / out segmented toggle on the register cash page.
// Presentation only: both movement forms stay in the DOM
// with their own endpoints and fields; the toggle switches
// which section is on show. Without JS the toggle stays
// hidden and both sections simply stack, as before.
(() => {
    const toggle = document.querySelector("[data-cash-toggle]");
    if (!toggle) {
        return;
    }
    const panels = Array.from(document.querySelectorAll("[data-cash-panel]"));
    if (panels.length < 2) {
        return;
    }
    const buttons = Array.from(toggle.querySelectorAll("[data-cash-show]"));
    const show = (name) => {
        panels.forEach((panel) => {
            panel.hidden = panel.dataset.cashPanel !== name;
        });
        buttons.forEach((button) => {
            const active = button.dataset.cashShow === name;
            button.setAttribute("aria-pressed", active ? "true" : "false");
            button.classList.toggle("is-active", active);
        });
    };
    buttons.forEach((button) => {
        button.addEventListener("click", () => show(button.dataset.cashShow));
    });
    toggle.hidden = false;
    show("in");
})();

// DV-19: the takeout slip's payment choice. The tender
// fields show only for Pay now; with no JS they stay visible
// and the server ignores them for Pay at pickup. Delegated,
// because the slip is swapped in by htmx.
function syncPayChoice(root) {
    (root || document).querySelectorAll("[data-pay-choice]").forEach(function (box) {
        const now = box.querySelector("input[name='pay'][value='now']");
        const fields = box.querySelector("[data-pay-now-fields]");
        if (now && fields) {
            fields.hidden = !now.checked;
        }
    });
}
document.addEventListener("change", function (event) {
    if (event.target.matches && event.target.matches("[data-pay-choice] input[name='pay']")) {
        syncPayChoice(event.target.closest("[data-pay-choice]").parentNode);
    }
});
document.addEventListener("htmx:afterSwap", function (event) {
    syncPayChoice(event.target);
});
syncPayChoice(document);

// UX Wave 1, Batch C.
//
// Alert sound and flash (UX-K1, spec §7.4–7.5). The KDS
// board and the service board mark the things that should
// alert with data-alert-id (today's Placed cards; open calls,
// ready-for-pickup rows and dine-in orders ready to serve). The first render is the
// baseline and never alerts; after each board swap an id this
// screen has not shown since it opened flashes, chimes once
// when sound is on, and raises a timuru:alert event. The sound
// choice is kept on the device only; the flash always shows
// (owner answer UQ-5).
(() => {
    const scope = document.querySelector("[data-alert-scope]");
    if (!scope) {
        return;
    }
    const key = scope.getAttribute("data-alert-scope");
    const toggle = document.querySelector('[data-sound-toggle="' + key + '"]');
    const newText = scope.getAttribute("data-alert-new-text") || "";
    const FRESH_MS = 10000;
    const reduced = window.matchMedia
        && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const seen = new Map();
    let soundOn = false;
    let ctx = null;
    try {
        soundOn = window.localStorage.getItem(key) === "1";
    } catch (error) {
        soundOn = false;
    }
    const store = (on) => {
        try {
            window.localStorage.setItem(key, on ? "1" : "0");
        } catch (error) {
            // A device that cannot store keeps the choice for this visit.
        }
    };
    const render = () => {
        if (!toggle) {
            return;
        }
        const blocked = soundOn && (!ctx || ctx.state !== "running");
        toggle.setAttribute("aria-pressed", soundOn ? "true" : "false");
        toggle.classList.toggle("is-on", soundOn && !blocked);
        toggle.classList.toggle("is-blocked", blocked);
        toggle.textContent = blocked
            ? toggle.dataset.textBlocked
            : (soundOn ? toggle.dataset.textOn : toggle.dataset.textOff);
    };
    const context = () => {
        if (!ctx) {
            const Audio = window.AudioContext || window.webkitAudioContext;
            if (!Audio) {
                return null;
            }
            ctx = new Audio();
            ctx.onstatechange = render;
        }
        return ctx;
    };
    // A short two-tone chime, about 0.6 s, made in the browser.
    const chime = () => {
        if (!ctx || ctx.state !== "running") {
            return false;
        }
        const t = ctx.currentTime;
        [[784, 0, 0.3], [1047, 0.22, 0.38]].forEach(([freq, start, length]) => {
            const osc = ctx.createOscillator();
            const gain = ctx.createGain();
            osc.type = "sine";
            osc.frequency.value = freq;
            gain.gain.setValueAtTime(0.0001, t + start);
            gain.gain.exponentialRampToValueAtTime(0.3, t + start + 0.02);
            gain.gain.exponentialRampToValueAtTime(0.0001, t + start + length);
            osc.connect(gain);
            gain.connect(ctx.destination);
            osc.start(t + start);
            osc.stop(t + start + length + 0.02);
        });
        return true;
    };
    const unlock = (thenChime) => {
        const audio = context();
        if (!audio) {
            render();
            return;
        }
        audio.resume().then(() => {
            render();
            if (thenChime) {
                chime();
            }
        }, render);
    };
    if (soundOn) {
        context();
    }
    render();
    if (toggle) {
        toggle.addEventListener("click", () => {
            if (soundOn && ctx && ctx.state === "running") {
                soundOn = false;
                store(false);
                render();
                return;
            }
            // Turning sound on, or restoring it after the
            // browser blocked it: this tap unlocks audio and
            // plays the alert once as a test.
            soundOn = true;
            store(true);
            unlock(true);
        });
    }
    // Any tap on the page also lifts a browser block.
    document.addEventListener("pointerdown", () => {
        if (soundOn && ctx && ctx.state !== "running") {
            unlock(false);
        }
    }, true);
    const mark = (el, first, age) => {
        el.classList.add("alert-new");
        if (first && !reduced) {
            el.classList.add("alert-pulse");
        }
        const host = el.tagName === "TR" ? el.cells[0]
            : (el.querySelector(".kds-card-head") || el);
        let tag = null;
        if (host && newText) {
            tag = document.createElement("span");
            tag.className = "alert-new-tag";
            tag.textContent = newText;
            host.insertBefore(tag, host.firstChild);
        }
        window.setTimeout(() => {
            el.classList.remove("alert-new", "alert-pulse");
            if (tag) {
                tag.remove();
            }
        }, Math.max(0, FRESH_MS - age));
    };
    scope.querySelectorAll("[data-alert-id]").forEach((el) => {
        seen.set(el.getAttribute("data-alert-id"), 0);
    });
    document.body.addEventListener("htmx:afterSwap", (event) => {
        if (event.detail.target !== scope) {
            return;
        }
        const now = Date.now();
        const fresh = [];
        const present = new Set();
        scope.querySelectorAll("[data-alert-id]").forEach((el) => {
            const id = el.getAttribute("data-alert-id");
            present.add(id);
            if (!seen.has(id)) {
                seen.set(id, now);
                fresh.push(id);
                mark(el, true, 0);
            } else {
                const first = seen.get(id);
                if (first && now - first < FRESH_MS) {
                    mark(el, false, now - first);
                }
            }
        });
        // An id that has left the board and is past its fresh
        // window is forgotten, so the map stays the size of the
        // board on a day-long screen. A card never returns to an
        // alerting place once it has left it (Placed moves on;
        // a resolved call or a collected pickup is gone).
        seen.forEach((first, id) => {
            if (!present.has(id) && now - first >= FRESH_MS) {
                seen.delete(id);
            }
        });
        if (fresh.length) {
            const played = soundOn ? chime() : false;
            scope.dispatchEvent(new CustomEvent("timuru:alert", {
                bubbles: true,
                detail: { ids: fresh, sound: soundOn ? (played ? "played" : "blocked") : "off" },
            }));
        }
    });
})();

// Kitchen dark theme (UX-K2): kept on the device only. The
// class is set before first paint by the page's inline line;
// this keeps the button in step and saves the choice.
(() => {
    const button = document.querySelector("[data-dark-toggle]");
    if (!button) {
        return;
    }
    const apply = (on) => {
        document.body.classList.toggle("kds-dark", on);
        button.setAttribute("aria-pressed", on ? "true" : "false");
    };
    apply(document.body.classList.contains("kds-dark"));
    button.addEventListener("click", () => {
        const on = !document.body.classList.contains("kds-dark");
        apply(on);
        try {
            window.localStorage.setItem("kds-dark", on ? "1" : "0");
        } catch (error) {
            // Not stored: the choice lasts for this visit.
        }
    });
})();

// KDS ⋯ menus (UX-K4) close on a tap outside or Escape, like
// any menu. An open menu holds the board's refresh (and so its
// alerts), so it must not stay open by accident.
document.addEventListener("click", (event) => {
    document.querySelectorAll("details.kds-more[open]").forEach((menu) => {
        if (!menu.contains(event.target)) {
            menu.removeAttribute("open");
        }
    });
});
document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") {
        return;
    }
    document.querySelectorAll("details.kds-more[open]").forEach((menu) => {
        menu.removeAttribute("open");
        const summary = menu.querySelector("summary");
        if (summary) {
            summary.focus();
        }
    });
});

// Test print (UX-M3): a station's button stays disabled while
// its test is still waiting, so one tap is one test.
document.body.addEventListener("htmx:afterSettle", () => {
    document.querySelectorAll("[data-printer-test]").forEach((button) => {
        const region = document.getElementById("printer-test-" + button.getAttribute("data-printer-test"));
        button.disabled = Boolean(region && region.querySelector("[data-test-pending]"));
    });
});

// UX-X3: one feedback system. A success line marked
// data-toast (server flash or template notice) is lifted
// out of the page into the toast host: one toast at a
// time, closed after 3 s or on tap / Esc. Without
// JavaScript the line simply stays inline. A request
// that never reaches the server raises the connection
// toast, which stays until dismissed. Background polls
// stay silent: they retry on their own.
(() => {
    const host = document.querySelector("[data-toast-host]");
    if (!host) {
        return;
    }
    let current = null;
    let timer = null;
    const close = () => {
        if (timer) {
            clearTimeout(timer);
            timer = null;
        }
        if (current) {
            current.remove();
            current = null;
        }
    };
    const show = (message, isError) => {
        close();
        const toast = document.createElement("div");
        toast.className = "admin-toast" + (isError ? " is-error" : "");
        toast.setAttribute("role", isError ? "alert" : "status");
        const text = document.createElement("span");
        text.className = "admin-toast-text";
        text.textContent = message;
        const dismiss = document.createElement("button");
        dismiss.type = "button";
        dismiss.className = "admin-toast-close";
        dismiss.setAttribute("aria-label", host.dataset.toastDismiss || "");
        dismiss.textContent = "×";
        dismiss.addEventListener("click", close);
        if (!isError) {
            toast.addEventListener("click", close);
        }
        toast.append(text, dismiss);
        host.appendChild(toast);
        current = toast;
        if (!isError) {
            timer = setTimeout(close, 3000);
        }
    };
    const lift = () => {
        // A refusal is lifted too, as the red box that stays: at
        // the top of a scrolled board nobody would see it, and
        // the next refresh would take it away.
        document.querySelectorAll("[data-toast-error]").forEach((line) => {
            const message = line.textContent.trim();
            line.remove();
            if (message) {
                show(message, true);
            }
        });
        document.querySelectorAll("[data-toast]").forEach((line) => {
            if (host.contains(line)) {
                return;
            }
            const message = line.textContent.trim();
            line.remove();
            if (message) {
                show(message, false);
            }
        });
    };
    lift();
    document.body.addEventListener("htmx:afterSettle", lift);
    document.body.addEventListener("htmx:oobAfterSwap", lift);
    document.addEventListener("keydown", (event) => {
        if (event.key === "Escape" && current) {
            close();
        }
    });
    const isBackground = (elt) => {
        if (!elt || !elt.getAttribute) {
            return false;
        }
        if (elt.hasAttribute("data-poll") || elt.hasAttribute("data-test-pending")) {
            return true;
        }
        return /\bevery\b/.test(elt.getAttribute("hx-trigger") || "");
    };
    // The next action answers for itself: the last refusal goes.
    document.body.addEventListener("htmx:beforeRequest", (event) => {
        if (current && current.classList.contains("is-error") && !isBackground(event.detail.elt)) {
            close();
        }
    });
    const connectionLost = (event) => {
        // UX-X6: the connection bar speaks for a lost
        // connection where the page carries it.
        if (window.timuruConnection || isBackground(event.detail && event.detail.elt)) {
            return;
        }
        show(host.dataset.toastConnError || "", true);
    };
    document.body.addEventListener("htmx:sendError", connectionLost);
    document.body.addEventListener("htmx:timeout", connectionLost);
    // A refused action (any 4xx or 5xx answer) is not swapped
    // in, so without this the page looked untouched and staff
    // could believe the action worked. The server's own words
    // are shown, from its styled error page; they stay until
    // dismissed. A poll that fails stays silent.
    document.body.addEventListener("htmx:responseError", (event) => {
        const detail = event.detail || {};
        if (isBackground(detail.elt)) {
            return;
        }
        let message = "";
        const type = detail.xhr ? (detail.xhr.getResponseHeader("content-type") || "") : "";
        if (type.includes("text/html")) {
            const page = new DOMParser().parseFromString(detail.xhr.responseText || "", "text/html");
            const line = page.querySelector(".admin-error .admin-note, #main-content > .admin-note, .form-error");
            message = line ? line.textContent.trim() : "";
        }
        show(message || host.dataset.toastActionError || "", true);
    });
    window.timuruToast = show;
})();

// UX-X4: thousands separators on yen fields (data-yen)
// while typing, the caret kept after the same digit; the
// posted value is digits only (htmx parameters and plain
// form posts alike). Text that is not an amount stays as
// typed and is marked invalid; the server says why. While a
// Japanese keyboard is composing, the field is left alone:
// rewriting it then would drop the digits being entered.
(() => {
    const format = (field) => {
        const raw = field.value;
        const caret = field.selectionStart;
        const digitsBefore = caret == null ? null : halfWidth(raw.slice(0, caret)).replace(/\D/g, "").length;
        const digits = yenDigits(raw).replace(/^0+(?=\d)/, "");
        if (digits === "" && raw.trim() !== "") {
            field.setAttribute("aria-invalid", "true");
            field.dataset.yenInvalid = "";
            return;
        }
        if ("yenInvalid" in field.dataset) {
            field.removeAttribute("aria-invalid");
            delete field.dataset.yenInvalid;
        }
        const next = digits.replace(/\B(?=(\d{3})+$)/g, ",");
        if (next === raw) {
            return;
        }
        field.value = next;
        if (digitsBefore != null && document.activeElement === field) {
            let seen = 0;
            let pos = 0;
            while (pos < next.length && seen < digitsBefore) {
                if (/\d/.test(next[pos])) {
                    seen += 1;
                }
                pos += 1;
            }
            field.setSelectionRange(pos, pos);
        }
    };
    document.addEventListener("input", (event) => {
        const field = event.target;
        if (field && field.matches && field.matches("input[data-yen]") && !event.isComposing) {
            format(field);
        }
    }, true);
    document.addEventListener("compositionend", (event) => {
        const field = event.target;
        if (field && field.matches && field.matches("input[data-yen]")) {
            format(field);
            // The readouts (change, to collect) listen for input.
            field.dispatchEvent(new Event("input", { bubbles: true }));
        }
    }, true);
    document.querySelectorAll("input[data-yen]").forEach(format);
    document.body.addEventListener("htmx:afterSettle", () => {
        document.querySelectorAll("input[data-yen]").forEach(format);
    });
    document.body.addEventListener("htmx:configRequest", (event) => {
        const params = event.detail.parameters;
        const elt = event.detail.elt;
        const form = elt && elt.closest ? (elt.tagName === "FORM" ? elt : elt.closest("form")) : null;
        if (!form || !params) {
            return;
        }
        Array.from(form.elements).forEach((field) => {
            if (!field.matches("input[data-yen]") || !field.name) {
                return;
            }
            if (params instanceof FormData) {
                if (params.has(field.name)) {
                    params.set(field.name, yenPosted(field.value));
                }
            } else if (field.name in params) {
                params[field.name] = yenPosted(field.value);
            }
        });
    });
    document.addEventListener("submit", (event) => {
        const form = event.target;
        if (!form || form.tagName !== "FORM" || event.defaultPrevented) {
            return;
        }
        form.querySelectorAll("input[data-yen]").forEach((field) => {
            field.value = yenPosted(field.value);
        });
    });
})();

// UX-C1: the payment panel (S-12 Record payment, S-08 Pay
// now). Cash / Card toggles drive the method select (kept,
// hidden, so a no-JS post is unchanged); To collect follows
// the part typed under "Pay part of the bill"; the change
// box reads the change, "No change", "Short by ¥n" or the
// prompt for the amount received. While cash is short or
// empty the record button is disabled with the box as its
// reason (owner answer UQ2-1); the server refusal stays the
// backstop. Display only: the server records the payment.
(() => {
    const methodOf = (root) => root.querySelector(
        "select[name='" + (root.dataset.methodField || "method") + "']");
    const yenLabel = (n) => "\uFFE5" + n.toLocaleString("en-US");
    const update = (root) => {
        const method = methodOf(root);
        const value = method ? method.value : "cash";
        const cash = value === "cash";
        root.querySelectorAll("[data-pay-method]").forEach((button) => {
            button.setAttribute("aria-pressed", button.dataset.payMethod === value ? "true" : "false");
        });
        root.querySelectorAll("[data-pay-cash-only]").forEach((el) => {
            if (!el.hasAttribute("data-change-readout")) {
                el.hidden = !cash;
            }
        });
        const collect = counterCollectYen(root);
        const collectEl = root.querySelector("[data-pay-collect]");
        if (collectEl && collect > 0) {
            collectEl.textContent = yenLabel(collect);
        }
        const readout = root.querySelector("[data-change-readout]");
        const amount = readout ? readout.querySelector("[data-change-amount]") : null;
        const prefix = readout ? readout.querySelector("[data-change-prefix]") : null;
        let blocked = false;
        if (readout && amount) {
            readout.classList.remove("is-short", "is-prompt");
            if (!cash) {
                readout.hidden = true;
            } else {
                const field = root.querySelector("input[name='tendered_yen']");
                const tendered = yenValue(field);
                if (prefix) {
                    prefix.hidden = true;
                }
                // Text that is no amount, or more than the nine
                // digits the server takes, says so here.
                const unreadable = field && field.value.trim() !== ""
                    && (Number.isNaN(tendered) || tendered > 999999999);
                if (unreadable && root.dataset.textInvalid) {
                    readout.classList.add("is-short");
                    amount.textContent = root.dataset.textInvalid;
                    blocked = true;
                } else if (Number.isNaN(tendered) && collect > 0) {
                    readout.classList.add("is-prompt");
                    amount.textContent = root.dataset.textEnter || "";
                    blocked = true;
                } else if (tendered < collect) {
                    readout.classList.add("is-short");
                    amount.textContent = fillSlot(root.dataset.textShort, yenLabel(collect - tendered));
                    blocked = true;
                } else if (tendered > collect) {
                    if (prefix) {
                        prefix.hidden = false;
                    }
                    amount.textContent = yenLabel(tendered - collect);
                } else {
                    amount.textContent = readout.dataset.noChangeText || "";
                }
                readout.hidden = false;
            }
        }
        const submit = root.querySelector("[data-pay-submit]");
        if (submit) {
            submit.disabled = blocked;
        }
    };
    const enhance = (root) => {
        const method = methodOf(root);
        if (method && !root.querySelector("[data-pay-method]")) {
            const group = document.createElement("div");
            group.className = "pay-panel-toggles";
            group.setAttribute("role", "group");
            const label = method.closest("label");
            const labelText = label && label.firstChild ? label.firstChild.textContent.trim() : "";
            group.setAttribute("aria-label", labelText);
            [["cash", root.dataset.textCash], ["card_external", root.dataset.textCard]].forEach(([key, text]) => {
                const button = document.createElement("button");
                button.type = "button";
                button.className = "pay-panel-toggle";
                button.dataset.payMethod = key;
                button.textContent = text || key;
                button.addEventListener("click", () => {
                    method.value = key;
                    method.dispatchEvent(new Event("change", { bubbles: true }));
                    update(root);
                });
                group.appendChild(button);
            });
            (label || method).insertAdjacentElement("afterend", group);
            root.classList.add("is-enhanced");
        }
        update(root);
    };
    const all = () => document.querySelectorAll("[data-pay-panel]").forEach(enhance);
    all();
    document.body.addEventListener("htmx:afterSettle", all);
    ["input", "change"].forEach((type) => {
        document.addEventListener(type, (event) => {
            const root = event.target && event.target.closest ? event.target.closest("[data-pay-panel]") : null;
            if (root) {
                update(root);
            }
        });
    });
})();

// UX-C4: split evenly on the bill's payment panel. A display
// aid only: it fills the existing "pay part" amount field;
// each part is recorded as an ordinary payment and the
// server validates it exactly as a typed part. The split
// count and the parts already paid are remembered on this
// device per bill (localStorage), never sent anywhere. Each
// next part is floor(remaining / parts left); the last part
// takes the remaining balance, so a part paid as a round
// number re-spreads the rest (UQ5-4).
const splitParts = (remaining, left) => {
    if (left < 1 || remaining < 1) {
        return [];
    }
    const base = Math.floor(remaining / left);
    const parts = [];
    for (let i = 0; i < left - 1; i += 1) {
        parts.push(base);
    }
    parts.push(remaining - base * (left - 1));
    return parts;
};
(() => {
    const keyOf = (id) => "timuru.split." + id;
    const load = (id) => {
        try {
            return JSON.parse(window.localStorage.getItem(keyOf(id)) || "null");
        } catch (_) {
            return null;
        }
    };
    const save = (id, state) => {
        try {
            if (state) {
                window.localStorage.setItem(keyOf(id), JSON.stringify(state));
            } else {
                window.localStorage.removeItem(keyOf(id));
            }
        } catch (_) {
            /* storage unavailable: the helper still works for this view */
        }
    };
    const clearClosed = () => {
        document.querySelectorAll("[data-split-clear]").forEach((marker) => save(marker.dataset.splitClear, null));
    };
    const yen = (n) => "￥" + n.toLocaleString("en-US");
    const fill = (template, n, amount) => (template || "").replace("{n}", String(n)).replace("{amount}", amount);
    const render = (root) => {
        const id = root.dataset.splitSession;
        const remaining = parseInt(root.dataset.collectYen || "0", 10);
        const field = root.querySelector("[name='amount_yen']");
        if (!id || !field || Number.isNaN(remaining)) {
            return;
        }
        let host = root.querySelector("[data-split-host]");
        if (!host) {
            host = document.createElement("div");
            host.className = "pay-split";
            host.setAttribute("data-split-host", "");
            const part = root.querySelector(".pay-panel-part");
            (part || field).insertAdjacentElement("afterend", host);
        }
        host.textContent = "";
        let state = load(id);
        // A payment since the last view: the balance fell, so
        // the difference is the part just paid. A balance that
        // rose (unlock, discount change) starts over.
        if (state && remaining > state.last) {
            state = null;
            save(id, null);
        } else if (state && remaining < state.last) {
            state.paid.push(state.last - remaining);
            state.last = remaining;
            state.selected = null;
            save(id, state);
        }
        if (remaining < 2 && !state) {
            return;
        }
        if (!state) {
            const open = document.createElement("button");
            open.type = "button";
            open.className = "link-button pay-split-open";
            open.textContent = root.dataset.splitText || "";
            open.addEventListener("click", () => {
                const n = Math.min(2, remaining);
                save(id, { n, paid: [], last: remaining, selected: null });
                render(root);
            });
            host.appendChild(open);
            return;
        }
        const maxN = Math.min(20, state.paid.length + remaining);
        const left = Math.max(1, state.n - state.paid.length);
        const parts = splitParts(remaining, left);
        const stepper = document.createElement("div");
        stepper.className = "pay-split-stepper";
        const label = document.createElement("span");
        label.textContent = root.dataset.splitPeople || "";
        const count = document.createElement("strong");
        count.className = "pay-split-count";
        count.setAttribute("aria-live", "polite");
        count.textContent = String(state.n);
        const step = (delta, text) => {
            const button = document.createElement("button");
            button.type = "button";
            button.className = "qty-button pay-split-step";
            button.setAttribute("aria-label", text || "");
            button.textContent = delta < 0 ? "−" : "+";
            const next = state.n + delta;
            button.disabled = next < Math.max(2, state.paid.length + 1) || next > maxN;
            button.addEventListener("click", () => {
                state.n = next;
                state.selected = null;
                save(id, state);
                render(root);
            });
            return button;
        };
        stepper.append(label, step(-1, root.dataset.splitFewer), count, step(1, root.dataset.splitMore));
        host.appendChild(stepper);
        const list = document.createElement("div");
        list.className = "pay-split-parts";
        list.setAttribute("role", "group");
        list.setAttribute("aria-label", root.dataset.splitText || "");
        state.paid.forEach((amount, index) => {
            const done = document.createElement("span");
            done.className = "pay-split-part is-paid";
            done.textContent = "✓ " + fill(root.dataset.splitPaid, index + 1, yen(amount));
            list.appendChild(done);
        });
        parts.forEach((amount, index) => {
            const button = document.createElement("button");
            button.type = "button";
            button.className = "pay-split-part";
            button.dataset.splitAmount = String(amount);
            button.setAttribute("aria-pressed", state.selected === index ? "true" : "false");
            button.textContent = fill(root.dataset.splitPart, state.paid.length + index + 1, yen(amount));
            button.addEventListener("click", () => choose(root, index));
            list.appendChild(button);
        });
        host.appendChild(list);
        const hint = document.createElement("p");
        hint.className = "admin-note";
        hint.textContent = root.dataset.splitHint || "";
        host.appendChild(hint);
        const cancel = document.createElement("button");
        cancel.type = "button";
        cancel.className = "link-button pay-split-cancel";
        cancel.textContent = root.dataset.splitCancel || "";
        cancel.addEventListener("click", () => {
            save(id, null);
            field.value = String(remaining);
            field.dispatchEvent(new Event("input", { bubbles: true }));
            render(root);
        });
        host.appendChild(cancel);
        if (parts.length) {
            // Re-apply the chosen part after any swap (a refusal
            // re-renders the panel with the full balance).
            const keep = state.selected !== null && state.selected < parts.length;
            choose(root, keep ? state.selected : 0);
        }
    };
    // Puts one part's amount into the existing pay-part field
    // and refreshes the panel (To collect, change box).
    const choose = (root, index) => {
        const id = root.dataset.splitSession;
        const state = load(id);
        const button = root.querySelectorAll("button.pay-split-part")[index];
        const field = root.querySelector("[name='amount_yen']");
        if (!state || !button || !field) {
            return;
        }
        state.selected = index;
        save(id, state);
        root.querySelectorAll("button.pay-split-part").forEach((other, i) => {
            other.setAttribute("aria-pressed", i === index ? "true" : "false");
        });
        field.value = button.dataset.splitAmount;
        field.dispatchEvent(new Event("input", { bubbles: true }));
    };
    const all = () => {
        clearClosed();
        document.querySelectorAll("[data-pay-panel][data-split-session]").forEach(render);
    };
    all();
    document.body.addEventListener("htmx:afterSettle", all);
})();

// UX-M6: the sold-outs list. The name filter hides rows
// (and empty categories); the save button counts the ticks
// that differ from the list as loaded and is disabled at 0.
(() => {
    const form = document.querySelector("[data-soldouts]");
    if (!form) {
        return;
    }
    const save = form.querySelector("[data-soldouts-save]");
    const filter = form.querySelector("[data-soldouts-filter]");
    const plain = save ? save.textContent : "";
    const count = () => {
        let changed = 0;
        form.querySelectorAll("input[type='checkbox'][data-loaded]").forEach((box) => {
            if ((box.checked ? "1" : "0") !== box.dataset.loaded) {
                changed += 1;
            }
        });
        if (save) {
            save.disabled = changed === 0;
            save.textContent = changed === 0 ? plain : fillSlot(form.dataset.saveText, String(changed));
        }
    };
    form.addEventListener("change", count);
    if (filter) {
        filter.addEventListener("input", () => {
            const needle = filter.value.trim().toLowerCase();
            form.querySelectorAll("[data-soldouts-group]").forEach((group) => {
                let any = false;
                group.querySelectorAll("[data-name]").forEach((row) => {
                    const hit = !needle || row.dataset.name.toLowerCase().includes(needle);
                    row.hidden = !hit;
                    any = any || hit;
                });
                group.hidden = !any;
            });
        });
    }
    count();
})();

// UX-X5 (README section 1.6 A4): the order-entry slip and the
// Home tiles are swapped whole (outerHTML), and a live region
// that is itself replaced is never announced. One persistent
// polite region in the layout reads the change instead: the
// slip's new total, or the Home badges when any of them moved.
(function () {
    const live = document.getElementById("a11y-live");
    if (!live) {
        return;
    }
    const clean = (text) => text.replace(/\s+/g, " ").trim();
    const homeSummary = () => {
        const parts = [];
        document.querySelectorAll("#home-groups .home-op").forEach((tile) => {
            const badge = tile.querySelector(".home-op-badge");
            const label = tile.querySelector(".home-op-label");
            if (badge && label) {
                parts.push(clean(label.textContent) + " " + clean(badge.textContent).replace(/^,\s*/, ""));
            }
        });
        return parts.join(", ");
    };
    const slipSummary = () => {
        const total = document.querySelector("#current-order .pos-slip-total");
        return total ? (document.body.dataset.textTotal || "Total") + " " + clean(total.textContent) : "";
    };
    let lastHome = homeSummary();
    let lastSlip = slipSummary();
    const say = (text) => {
        live.textContent = "";
        window.setTimeout(() => {
            live.textContent = text;
        }, 50);
    };
    document.body.addEventListener("htmx:afterSwap", () => {
        const home = homeSummary();
        if (home !== lastHome) {
            lastHome = home;
            if (home) {
                say(home);
            }
        }
        const slip = slipSummary();
        if (slip !== lastSlip) {
            lastSlip = slip;
            if (slip) {
                say(slip);
            }
        }
    });
})();


// UX-M9: the ⓘ notes on the Day report. A tap or Enter on
// the button opens its note and closes any other; a second
// tap or Esc closes it. Delegated, so notes inside a swapped
// report body work without rebinding.
(function () {
    const closeAll = (except) => {
        document.querySelectorAll("[data-info-tip][aria-expanded='true']").forEach((button) => {
            if (button === except) {
                return;
            }
            button.setAttribute("aria-expanded", "false");
            const note = document.getElementById(button.getAttribute("aria-controls"));
            if (note) {
                note.hidden = true;
            }
        });
    };
    document.addEventListener("click", (event) => {
        const button = event.target.closest("[data-info-tip]");
        if (!button) {
            return;
        }
        const note = document.getElementById(button.getAttribute("aria-controls"));
        if (!note) {
            return;
        }
        const open = button.getAttribute("aria-expanded") !== "true";
        closeAll(button);
        button.setAttribute("aria-expanded", open ? "true" : "false");
        note.hidden = !open;
    });
    document.addEventListener("keydown", (event) => {
        if (event.key !== "Escape") {
            return;
        }
        const open = document.querySelector("[data-info-tip][aria-expanded='true']");
        if (open) {
            closeAll(null);
            open.focus();
        }
    });
})();

// UX-M7: the regenerate-all button stays disabled until the
// typed branch name matches (trimmed, exact). The server
// compares again; this only saves a refused round trip.
(() => {
    const sync = (input) => {
        const form = input.closest("[data-confirm-form]");
        const button = form && form.querySelector("[data-confirm-submit]");
        if (!button) return;
        const expected = (input.getAttribute("data-confirm-name") || "").trim();
        button.disabled = expected === "" || input.value.trim() !== expected;
    };
    document.addEventListener("input", (event) => {
        const input = event.target;
        if (input && input.matches && input.matches("[data-confirm-name]")) sync(input);
    });
})();

/* Comfort pass (UX-2): disclosures that open on wide screens
   ([data-open-wide], at >= 768px) and keep the person's own
   open/closed choice across htmx swaps such as the board's
   30-second poll ([data-remember-open="key"], per tab). */
(function () {
    var wide = window.matchMedia("(min-width: 768px)");
    function key(el) { return "open:" + el.getAttribute("data-remember-open"); }
    function apply(root) {
        (root || document).querySelectorAll("details[data-open-wide], details[data-remember-open]").forEach(function (el) {
            var saved = null;
            if (el.hasAttribute("data-remember-open")) {
                try { saved = sessionStorage.getItem(key(el)); } catch (e) { saved = null; }
            }
            if (saved === "1") { el.open = true; }
            else if (saved === "0") { el.open = false; }
            else if (el.hasAttribute("data-open-wide") && wide.matches) { el.open = true; }
            if (!el.dataset.rememberBound && el.hasAttribute("data-remember-open")) {
                el.dataset.rememberBound = "1";
                el.addEventListener("toggle", function () {
                    if (el.dataset.applying === "1") { return; }
                    try { sessionStorage.setItem(key(el), el.open ? "1" : "0"); } catch (e) { /* private mode */ }
                });
            }
        });
    }
    function applyQuiet(root) {
        var all = (root || document).querySelectorAll("details[data-remember-open]");
        all.forEach(function (el) { el.dataset.applying = "1"; });
        apply(root);
        setTimeout(function () { all.forEach(function (el) { delete el.dataset.applying; }); }, 0);
    }
    applyQuiet(document);
    document.body.addEventListener("htmx:afterSwap", function () { applyQuiet(document); });
})();

/* Comfort pass: buttons a form auto-submits for are hidden
   when scripts run ([data-js-hide]); without scripts they
   stay as the fallback. */
document.querySelectorAll("[data-js-hide]").forEach(function (el) { el.hidden = true; });

/* Comfort pass (UX-4): on narrow screens the counter's order
   slip opens as a bottom sheet from the action bar's count
   button. The open state lives on <body>, so it survives the
   slip's and the bar's htmx swaps. A takeout order needs the
   customer's name and phone, which are in the slip: while it is
   closed the main button opens it at those fields. */
(function () {
    if (!document.getElementById("pos-actionbar")) { return; }
    var body = document.body;
    var narrow = window.matchMedia("(max-width: 900px)");
    function sync() {
        var open = body.classList.contains("pos-slip-open");
        document.querySelectorAll("[data-slip-toggle]").forEach(function (b) {
            b.setAttribute("aria-expanded", open ? "true" : "false");
        });
        document.dispatchEvent(new CustomEvent("timuru:slip-toggled"));
    }
    function setOpen(open) {
        body.classList.toggle("pos-slip-open", open);
        sync();
        if (open) {
            var slip = document.getElementById("current-order");
            if (slip) { slip.focus({ preventScroll: true }); }
        }
    }
    document.addEventListener("click", function (event) {
        var toggle = event.target.closest("[data-slip-toggle]");
        if (toggle) { setOpen(!body.classList.contains("pos-slip-open")); return; }
        if (narrow.matches && !body.classList.contains("pos-slip-open")
            && event.target.closest("[data-pos-primary]")) {
            event.preventDefault();
            setOpen(true);
            var opened = document.getElementById("current-order");
            var fields = document.getElementById("register-place-form");
            if (opened && fields) {
                opened.scrollTop += fields.getBoundingClientRect().top - opened.getBoundingClientRect().top;
            }
            return;
        }
        if (body.classList.contains("pos-slip-open")
            && !event.target.closest(".pos-slip")
            && !event.target.closest("#pos-actionbar")
            && !event.target.closest(".confirm-sheet")
            && !event.target.closest(".item-sheet-backdrop")) {
            setOpen(false);
        }
    });
    document.addEventListener("keydown", function (event) {
        if (event.key === "Escape" && body.classList.contains("pos-slip-open")) {
            setOpen(false);
            var t = document.querySelector("[data-slip-toggle]");
            if (t) { t.focus(); }
        }
    });
    narrow.addEventListener("change", function (q) { if (q.matches) { sync(); } else { setOpen(false); } });
    document.body.addEventListener("htmx:afterSwap", sync);
    document.addEventListener("timuru:slip-open", function () { if (narrow.matches) { setOpen(true); } });
    document.addEventListener("timuru:slip-close", function () { setOpen(false); });
    sync();
})();

/* Counter entry: the slip is replaced whole on every action, so
   what is typed in the takeout form (name, phone, discount,
   payment) is carried into the new one; only placing the order
   answers with its own form. The bar's main button follows the
   payment choice, and a refused field takes the focus. */
(function () {
    const bar = document.getElementById("pos-actionbar");
    if (!bar) { return; }
    const placeForm = () => {
        const form = document.getElementById("register-place-form");
        return form && form.elements.pay ? form : null;
    };
    const carried = ["name", "phone", "bill_discount_kind", "bill_discount_value",
        "bill_discount_label", "pay_method", "tendered_yen"];
    let kept = null;
    let answered = false;
    document.body.addEventListener("htmx:beforeSwap", (event) => {
        const detail = event.detail || {};
        if (!detail.target || detail.target.id !== "current-order" || !detail.shouldSwap) {
            return;
        }
        answered = true;
        const form = placeForm();
        const path = detail.pathInfo ? detail.pathInfo.requestPath || "" : "";
        const placing = path.startsWith("/admin/counter-entry/place");
        kept = { scroll: detail.target.scrollTop, values: null, placing: placing };
        if (form && !placing) {
            kept.values = {};
            carried.forEach((name) => {
                const field = form.elements[name];
                if (field) { kept.values[name] = field.value; }
            });
            kept.values.pay = form.elements.pay.value;
        }
    });
    // Place order, or the payment's own words while Pay now is
    // chosen; it is off whenever the payment cannot be recorded.
    // On a phone with the slip closed it leads to the fields first.
    const narrow = window.matchMedia("(max-width: 900px)");
    const slipClosed = () => narrow.matches && !document.body.classList.contains("pos-slip-open");
    // Brings a refused field into view, clear of the message that
    // stays at the top of the screen, and focuses it.
    const showWrong = (field) => {
        if (slipClosed()) {
            document.dispatchEvent(new CustomEvent("timuru:slip-open"));
        }
        if (field.offsetParent === null) {
            return;
        }
        field.focus();
        if (narrow.matches) {
            field.scrollIntoView({ block: "center" });
        }
    };
    const syncMain = () => {
        const main = document.querySelector("#pos-actionbar [data-pos-primary]");
        const form = placeForm();
        if (!main || !form || form.classList.contains("htmx-request")) {
            return;
        }
        if (slipClosed()) {
            main.textContent = main.dataset.textDetails;
            main.disabled = "cartEmpty" in main.dataset;
            return;
        }
        const now = form.elements.pay.value === "now";
        const pay = form.querySelector("[data-pay-now-submit]");
        main.textContent = now ? main.dataset.textPayNow : main.dataset.textPlace;
        main.disabled = "cartEmpty" in main.dataset || (now && !!pay && pay.disabled);
    };
    const measure = () => {
        const actionbar = document.getElementById("pos-actionbar");
        if (actionbar) {
            document.documentElement.style.setProperty("--pos-bar-h", actionbar.offsetHeight + "px");
        }
    };
    const settle = () => {
        if (answered) {
            answered = false;
            const slip = document.getElementById("current-order");
            const form = placeForm();
            const before = kept;
            kept = null;
            if (form && before && before.values) {
                carried.forEach((name) => {
                    const field = form.elements[name];
                    if (field && name in before.values) { field.value = before.values[name]; }
                });
                form.elements.pay.value = before.values.pay || "pickup";
                ["tendered_yen", "pay_method"].forEach((name) => {
                    const field = form.elements[name];
                    if (field) { field.dispatchEvent(new Event(name === "pay_method" ? "change" : "input", { bubbles: true })); }
                });
                const choice = form.querySelector("input[name='pay']:checked");
                if (choice) { choice.dispatchEvent(new Event("change", { bubbles: true })); }
                // The discount is quoted again for the new lines.
                if (before.values.bill_discount_kind) {
                    form.elements.bill_discount_kind.dispatchEvent(new Event("change", { bubbles: true }));
                }
            }
            if (slip && before) { slip.scrollTop = before.scroll; }
            const wrong = slip && slip.querySelector("[aria-invalid='true']");
            if (wrong && !(before && before.values && "yenInvalid" in wrong.dataset)) {
                showWrong(wrong);
            }
            // Placed: the slip is empty, so the menu shows again.
            if (slip && before && before.placing && !slip.hasAttribute("data-slip-active")) {
                document.dispatchEvent(new CustomEvent("timuru:slip-close"));
            }
        }
        syncMain();
        measure();
    };
    document.body.addEventListener("htmx:afterSettle", settle);
    // A corrected field is no longer marked.
    document.addEventListener("input", (event) => {
        const field = event.target;
        if (field && field.closest && field.closest("#current-order")
            && field.getAttribute("aria-invalid") && !("yenInvalid" in field.dataset)) {
            field.removeAttribute("aria-invalid");
        }
        syncMain();
    });
    document.addEventListener("change", syncMain);
    document.addEventListener("timuru:slip-toggled", () => { syncMain(); measure(); });
    document.addEventListener("click", () => window.setTimeout(() => { syncMain(); measure(); }, 0));
    window.addEventListener("resize", measure);
    // A plain page load after a refusal shows the same marks.
    const wrong = document.querySelector("#current-order [aria-invalid='true']");
    if (wrong) { showWrong(wrong); }
    syncMain();
    measure();
    // A custom item that went in leaves an empty panel for the
    // next one; a refused one stays as typed.
    document.body.addEventListener("htmx:afterRequest", (event) => {
        const form = event.detail && event.detail.elt;
        if (form && form.matches && form.matches(".pos-custom-form") && event.detail.successful
            && document.querySelector("#current-order .pos-line.just-added")) {
            form.reset();
        }
    });
})();
