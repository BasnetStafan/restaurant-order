// Restaurant storefront script.
// Plain vanilla JavaScript only, by project rule. Dynamic page updates are
// handled by the self hosted htmx file loaded before this script.

// A product image whose file is missing shows the neutral
// placeholder instead of the browser's broken-image icon. The
// capture-phase listener also covers images swapped in later
// (fragments swapped in later); the flag keeps it loop-safe.
function useNoImageFallback(img) {
    if (img.dataset.noImageFallback) {
        return;
    }
    img.dataset.noImageFallback = "1";
    img.src = "/assets/images/no-image.svg";
}
document.addEventListener(
    "error",
    function (event) {
        var img = event.target;
        if (
            img instanceof HTMLImageElement &&
            (img.getAttribute("src") || "").indexOf("/assets/") === 0
        ) {
            useNoImageFallback(img);
        }
    },
    true
);


document.addEventListener("DOMContentLoaded", function () {
    // Images that already failed before this script ran are
    // caught by the sweep: complete with no natural size.
    document.querySelectorAll("img").forEach(function (img) {
        if (
            img.complete &&
            img.naturalWidth === 0 &&
            (img.getAttribute("src") || "").indexOf("/assets/") === 0
        ) {
            useNoImageFallback(img);
        }
    });

    // The quantity stepper on the item pages is owned by
    // menu.js (the customer menu script) and bound only
    // there. A second binding here once made every tap
    // count twice (1 -> 3), so this script deliberately
    // does not touch the stepper.

});

    // Multiple-click proofing, one rule for every submission
    // in the app (design review D11, since made uniform): while
    // a request is in flight its submit buttons are disabled,
    // and they are re-enabled when the request completes --
    // success or failure, whether the answer is swapped in,
    // targets another element or is not swapped at all
    // (hx-swap="none"). A swapped-in answer brings fresh,
    // enabled controls of its own; re-enabling the old ones only
    // matters for the controls still on the page, and the
    // detached rest are unaffected. Only buttons this guard
    // disabled are marked and later re-enabled, so a button the
    // server rendered disabled (a sold-out stepper, say) keeps
    // its state.
    function setSubmitters(form, disabled) {
        form.querySelectorAll("button[type=submit], input[type=submit]").forEach(function (b) {
            if (disabled) {
                if (!b.disabled) {
                    b.dataset.guardDisabled = "1";
                    b.disabled = true;
                }
            } else if (b.dataset.guardDisabled === "1") {
                delete b.dataset.guardDisabled;
                b.disabled = false;
            }
        });
    }

    function setOne(elt, disabled) {
        if (disabled) {
            if (!elt.disabled) {
                elt.dataset.guardDisabled = "1";
                elt.disabled = true;
            }
        } else if (elt.dataset.guardDisabled === "1") {
            delete elt.dataset.guardDisabled;
            elt.disabled = false;
        }
    }

    // The element an htmx request belongs to. htmx reports it
    // as detail.elt on every request event (its triggerEvent
    // stamps the element it dispatches on into the detail
    // before dispatching), so the guard keys on that rather
    // than on event.target.
    function requestElement(event) {
        return (event.detail && event.detail.elt) || event.target;
    }

    function isSubmitter(elt) {
        return (elt.tagName === "BUTTON" && elt.type === "submit") ||
            (elt.tagName === "INPUT" && (elt.type === "submit" || elt.type === "image"));
    }

    // Applies the guard to one request element: a form's own
    // submitters; for a standalone submit control carrying its
    // own request (none in the current templates -- the rule is
    // uniform anyway), the control itself plus its form's
    // submitters. Any other element (the search box's
    // suggestion requests, the cart fragment's self-restore)
    // has no submitter to protect and is left alone.
    function guardRequest(event, disabled) {
        var elt = requestElement(event);
        if (!elt || !elt.tagName) {
            return;
        }
        if (elt.tagName === "FORM") {
            setSubmitters(elt, disabled);
        } else if (isSubmitter(elt)) {
            setOne(elt, disabled);
            var form = elt.closest ? elt.closest("form") : null;
            if (form) {
                setSubmitters(form, disabled);
            }
        }
    }

    document.addEventListener("htmx:beforeRequest", function (event) {
        guardRequest(event, true);
    });
    // htmx fires afterRequest on every way a request can end --
    // answer received, network error, abort, timeout -- so this
    // one listener is the whole re-enable rule, with no
    // condition left to go stale.
    document.addEventListener("htmx:afterRequest", function (event) {
        guardRequest(event, false);
    });

    // Plain (non-htmx) forms post the whole page; they get the
    // same rule in native form. The first submit marks the
    // form, and a repeat submit while the browser is still
    // working on the first is stopped outright. The buttons
    // disable a tick later, after the form's data is built, so
    // the clicked button's own name/value (the checkout form's
    // intent, say) still reaches the server. A submit that was
    // already cancelled -- a declined confirmation dialog,
    // above all -- never marks or disables anything, and htmx
    // forms are left to the pair above (htmx cancels their
    // native submit itself).
    document.addEventListener("submit", function (event) {
        var form = event.target;
        if (!form || form.tagName !== "FORM") {
            return;
        }
        if (event.defaultPrevented) {
            return;
        }
        if (form.hasAttribute("hx-post") || form.hasAttribute("hx-get") ||
            form.hasAttribute("hx-put") || form.hasAttribute("hx-patch") ||
            form.hasAttribute("hx-delete")) {
            return;
        }
        if (form.dataset.submitting === "1") {
            event.preventDefault();
            return;
        }
        form.dataset.submitting = "1";
        setTimeout(function () {
            setSubmitters(form, true);
        }, 0);
    });

    // A page restored from the back/forward cache keeps its
    // DOM, marks included: clear the guard's state so nothing
    // restored from history sits disabled.
    window.addEventListener("pageshow", function (event) {
        if (!event.persisted) {
            return;
        }
        document.querySelectorAll("form[data-submitting]").forEach(function (form) {
            delete form.dataset.submitting;
            setSubmitters(form, false);
        });
        document.querySelectorAll("[data-guard-disabled]").forEach(function (b) {
            delete b.dataset.guardDisabled;
            b.disabled = false;
        });
    });

    // Add-to-cart toast: the confirmation toast
    // (parts/cart_toast.html) shows for 3 seconds, then fades
    // out; its close button dismisses it at once. A toast
    // exists only in the add endpoint's answer, swapped in
    // out-of-band as a .toast inside #toast-region; a later
    // page load never re-renders it. The htmx swap replaces
    // the whole region element, so the observer watches
    // <body>'s child list (the region is a direct child)
    // rather than the region itself; a fresh toast node
    // restarts the timer, so adding again while a toast is up
    // replaces the message AND the 3 seconds.
    var TOAST_VISIBLE_MS = 3000;
    var toastTimer = null;
    var toastFadeTimer = null;
    var armedToast = null;

    function currentToast() {
        var region = document.getElementById("toast-region");
        return region ? region.querySelector(".toast") : null;
    }

    function dismissToast() {
        var toast = currentToast();
        if (toastTimer) {
            clearTimeout(toastTimer);
            toastTimer = null;
        }
        if (!toast) {
            armedToast = null;
            return;
        }
        // Reduced motion: no fade, the toast just disappears.
        if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
            toast.remove();
            armedToast = null;
            return;
        }
        toast.classList.add("toast-hide");
        if (toastFadeTimer) {
            clearTimeout(toastFadeTimer);
        }
        toastFadeTimer = setTimeout(function () {
            toast.remove();
            if (armedToast === toast) {
                armedToast = null;
            }
        }, 300);
    }

    function armToast() {
        var toast = currentToast();
        if (!toast) {
            armedToast = null;
            return;
        }
        if (toast === armedToast) {
            return;
        }
        armedToast = toast;
        if (toastTimer) {
            clearTimeout(toastTimer);
        }
        if (toastFadeTimer) {
            clearTimeout(toastFadeTimer);
        }
        toast.classList.remove("toast-hide");
        toastTimer = setTimeout(dismissToast, TOAST_VISIBLE_MS);
    }

    if ("MutationObserver" in window && document.body) {
        new MutationObserver(armToast).observe(document.body, { childList: true });
    }
    document.addEventListener("click", function (event) {
        if (event.target.closest && event.target.closest(".toast-close")) {
            dismissToast();
        }
    });

    // htmx failures were silent: an error status or a dropped
    // connection left the page looking untouched, so a shopper
    // could believe an add-to-cart went through. Show the same
    // toast the add endpoint returns, built here with a generic
    // retry message; the region's aria-live announces it too.
    function showErrorToast() {
        var region = document.getElementById("toast-region");
        if (!region) {
            return;
        }
        showToast(region.dataset.errorMessage || "通信に失敗しました。時間をおいて再度お試しください。");
    }

    // One toast with the given (catalogue) text, in the same
    // region, timing and Close button as "Added".
    function showToast(message) {
        var region = document.getElementById("toast-region");
        if (!region || !message) {
            return;
        }
        var toast = document.createElement("div");
        toast.className = "toast";
        toast.setAttribute("role", "status");
        var text = document.createElement("span");
        text.className = "toast-text";
        text.textContent = message;
        var close = document.createElement("button");
        close.type = "button";
        close.className = "toast-close";
        close.setAttribute("aria-label", region.dataset.closeLabel || "閉じる");
        close.textContent = "×";
        toast.appendChild(text);
        toast.appendChild(close);
        region.replaceChildren(toast);
        armToast();
    }

    document.addEventListener("htmx:responseError", showErrorToast);
    // UX-X6: a request that never reached the server is the
    // connection bar's to report (it says "Checking…" for a
    // send); a toast here would only repeat it.
    document.addEventListener("htmx:sendError", function () {
        if (!window.timuruConnection) {
            showErrorToast();
        }
    });

// Language toggle return path (C-05): the layouts render a
// hidden "next" field in each language form; fill it with the
// page the customer is actually on so switching language keeps
// their place. The server validates the value against the
// front's own pages and falls back to the front's menu, so a
// crafted value can never bounce the customer off-site.
document.addEventListener("DOMContentLoaded", function () {
    document.querySelectorAll("[data-lang-next]").forEach(function (input) {
        input.value = location.pathname;
    });
});

// Customer page auto-refresh (C-10, workbook DI-29 / TO-21):
// pages that opt in with data-page-refresh (the interval, in
// seconds) reload themselves on that interval so a customer
// sees order progress without tapping reload — under the same
// discipline as the staff orders board (RP-09): only while
// the tab is visible, never while a form submission is in
// flight (the multiple-click guard's submitting mark), and
// never while focus sits inside a form control. One rule is
// stricter here: once the customer has typed or changed
// anything in any form on the page, refresh defers for the
// rest of this page view — a half-typed bill request is never
// lost to a reload. The takeout status page carries
// data-refresh-resubmit instead: its result exists only as a
// POST response, so the refresh re-runs the lookup form.
// Pages whose live region has a fragment answer carry
// data-refresh-url/-target (the bill body, the orders
// rounds): the refresh swaps that region and the page
// itself never reloads.
(function () {
    var interacted = false;
    document.addEventListener("input", function () {
        interacted = true;
    });
    document.addEventListener("change", function () {
        interacted = true;
    });
    var armed = false;
    function arm() {
        if (armed) {
            return;
        }
        var marker = document.querySelector("[data-page-refresh]");
        if (!marker) {
            return;
        }
        armed = true;
        var seconds = parseInt(marker.getAttribute("data-page-refresh"), 10) || 30;
        setInterval(function () {
            if (document.hidden || interacted) {
                return;
            }
            if (document.querySelector("form[data-submitting='1']")) {
                return;
            }
            var active = document.activeElement;
            if (active && active.closest && active.closest("form") &&
                /^(INPUT|TEXTAREA|SELECT)$/.test(active.tagName)) {
                return;
            }
            // Re-read the marker each tick: an htmx swap may
            // have replaced it (the status result region
            // carries the heading).
            var current = document.querySelector("[data-page-refresh]");
            if (!current) {
                return;
            }
            if (current.hasAttribute("data-refresh-resubmit")) {
                var form = document.querySelector("form[data-status-lookup]");
                if (form) {
                    form.requestSubmit();
                }
                return;
            }
            var refreshUrl = current.getAttribute("data-refresh-url");
            var refreshTarget = current.getAttribute("data-refresh-target");
            if (refreshUrl && refreshTarget && window.htmx) {
                window.htmx.ajax("GET", refreshUrl, {
                    target: refreshTarget,
                    swap: "innerHTML",
                });
                return;
            }
            window.location.reload();
        }, seconds * 1000);
    }
    arm();
    // The postback build: a marker can arrive later, when
    // an htmx swap brings in the status result (its
    // heading carries the marker). Arm then, once. A
    // completed lookup also clears the typed flag: the
    // plain flow got that reset from its full reload, and
    // the lookup form's values are the submitted ones at
    // that point, so a resubmit refresh risks nothing
    // half-typed.
    document.addEventListener("htmx:afterSwap", function (event) {
        if (event.detail && event.detail.target &&
            event.detail.target.id === "status-result") {
            interacted = false;
        }
        arm();
    });
})();

// Bottom navigation (customer shell): the active entry is
// derived from the path — data-nav-exact matches the whole
// path, data-nav-match lists space-separated prefixes (the
// item detail pages belong to the menu entry). Without JS
// the bar simply shows no active entry; every link works
// either way.
(function () {
    "use strict";
    var path = window.location.pathname;
    document.querySelectorAll(".bottom-nav-link").forEach(function (link) {
        var active = false;
        var exact = link.getAttribute("data-nav-exact");
        if (exact && path === exact) {
            active = true;
        }
        var prefixes = (link.getAttribute("data-nav-match") || "").split(" ");
        prefixes.forEach(function (prefix) {
            if (prefix && (path === prefix || path.indexOf(prefix + "/") === 0)) {
                active = true;
            }
        });
        if (active) {
            link.classList.add("is-active");
            link.setAttribute("aria-current", "page");
        }
    });
})();

// Review sheet (UX-G4, C-07): Place order opens the sheet that
// lists exactly what will be sent; Send order inside it posts
// the order with the cart signature the sheet was rendered
// with (UQ-3 (a)). Back to cart, Esc and the backdrop close it
// and send nothing. Runs in the capture phase, before the
// multiple-click guard, so a sheet opened (not sent) never
// marks the form as submitting. Without <dialog> support or
// without this script, Place order posts directly, as before.
(function () {
    "use strict";
    document.addEventListener("submit", function (event) {
        var form = event.target;
        if (!form || !form.matches || !form.matches("form[data-review-open]")) {
            return;
        }
        var sheet = document.querySelector("dialog[data-review-sheet]");
        if (!sheet || typeof sheet.showModal !== "function") {
            return;
        }
        event.preventDefault();
        if (sheet.open) {
            return;
        }
        var opener = event.submitter || form.querySelector("button");
        sheet.addEventListener("close", function () {
            if (opener && opener.isConnected) {
                opener.focus();
            }
        }, { once: true });
        sheet.showModal();
        var back = sheet.querySelector("[data-review-back]");
        if (back) {
            back.focus();
        }
    }, true);
    document.addEventListener("click", function (event) {
        var target = event.target;
        if (!target || !target.closest) {
            return;
        }
        if (target.closest("[data-review-back]")) {
            var dialog = target.closest("dialog");
            if (dialog) {
                dialog.close();
            }
            return;
        }
        // A click on the dialog box itself is the backdrop.
        if (target.matches("dialog[data-review-sheet]")) {
            target.close();
        }
    });
})();

// Shared-cart refresh (UX-G5, C-05 / C-07): every phone at a
// table edits one cart. While a page carries the watch marker
// (the menu and the cart, only while ordering is open), it asks
// /cart/summary every 15 s and compares the signature with the
// one on the page. The page's own changes bring their new
// signature with them (the cart bar and the cart lines carry
// it), so a phone never toasts its own add. On a difference:
// the menu swaps in the new cart bar; the cart re-renders its
// lines; both show "Your table updated the cart". The poll
// pauses while the page is hidden, waits while a quantity field
// has focus, a post is in flight or the review sheet is open,
// stops once the session is frozen, and a failed poll is silent.
(function () {
    "use strict";
    if (!window.fetch || !window.DOMParser) {
        return;
    }
    var stopped = false;
    function current() {
        var el = document.querySelector("[data-cart-signature]");
        return el ? el.getAttribute("data-cart-signature") : null;
    }
    function busy() {
        if (document.querySelector("dialog[data-review-sheet][open]")) {
            return true;
        }
        if (document.querySelector("form[data-submitting='1']")) {
            return true;
        }
        var active = document.activeElement;
        return !!(active && active.closest && active.closest("#cart-lines") &&
            /^(INPUT|SELECT|TEXTAREA)$/.test(active.tagName));
    }
    function setBadge(count) {
        var badge = document.getElementById("cart-count");
        if (!badge || count === null) {
            return;
        }
        badge.textContent = count;
        badge.hidden = count === "0";
    }
    function parse(html) {
        return new DOMParser().parseFromString(html, "text/html");
    }
    function get(url) {
        return fetch(url, { credentials: "same-origin", headers: { "HX-Request": "true" } })
            .then(function (response) {
                return response.ok ? response.text() : null;
            });
    }
    function apply(summary, message) {
        var lines = document.getElementById("cart-lines");
        if (lines) {
            return get("/cart").then(function (html) {
                if (!html || busy()) {
                    return;
                }
                var page = parse(html);
                var fresh = page.getElementById("cart-lines");
                if (!fresh) {
                    return;
                }
                lines.innerHTML = fresh.innerHTML;
                if (window.htmx) {
                    window.htmx.process(lines);
                }
                var badge = page.getElementById("cart-count");
                setBadge(badge ? badge.textContent.trim() : null);
                showToast(message);
            });
        }
        var bar = document.getElementById("cart-bar");
        var freshBar = summary.querySelector("#cart-bar");
        if (bar && freshBar) {
            bar.replaceWith(document.importNode(freshBar, true));
            var count = freshBar.querySelector(".cart-badge");
            setBadge(count ? count.textContent.trim() : null);
        }
        showToast(message);
    }
    function tick() {
        if (stopped || document.hidden) {
            return;
        }
        var watch = document.querySelector("[data-cart-watch]");
        if (!watch || busy()) {
            return;
        }
        var seen = current();
        get("/cart/summary").then(function (html) {
            if (!html) {
                return;
            }
            var summary = parse(html).querySelector("[data-cart-summary]");
            if (!summary) {
                return;
            }
            if (summary.hasAttribute("data-frozen")) {
                stopped = true;
            }
            var signature = summary.getAttribute("data-cart-signature");
            // current() !== seen: this phone's own change landed
            // while the poll was out; its answer already
            // carries the newer state.
            if (seen === null || signature === seen || current() !== seen) {
                return;
            }
            return apply(summary, watch.getAttribute("data-message"));
        }).catch(function () {});
    }
    setInterval(tick, 15000);
})();

// Takeout ready signal (UX-G7, C-14): the result block carries
// the order's status. When a refresh shows "ready" after this
// page showed the same order in another status, the phone
// vibrates once (200 on, 100 off, 200 on); a first look or a
// reload that is already ready only shows the card. Once per
// order per browser session; where the browser cannot vibrate,
// the card alone signals.
(function () {
    "use strict";
    var seen = {};
    function check() {
        var result = document.querySelector("#status-result [data-order-id]");
        if (!result) {
            return;
        }
        var id = result.getAttribute("data-order-id");
        var status = result.getAttribute("data-order-status");
        var before = seen[id];
        seen[id] = status;
        if (status !== "ready" || !before || before === "ready") {
            return;
        }
        var key = "timuru:ready-vibrated:" + id;
        try {
            if (window.sessionStorage.getItem(key)) {
                return;
            }
            window.sessionStorage.setItem(key, "1");
        } catch (error) {
            // Storage unavailable: still signal this once.
        }
        if (navigator.vibrate) {
            navigator.vibrate([200, 100, 200]);
        }
    }
    check();
    document.addEventListener("htmx:afterSwap", function (event) {
        if (event.detail && event.detail.target && event.detail.target.id === "status-result") {
            check();
        }
    });
})();


// UX-G3: the call-staff reason sheet. A <details> disclosure
// works without script; with script, opening moves focus to the
// first reason, Esc, Cancel or a tap on the backdrop closes it,
// and focus returns to the button.
(() => {
    const close = (sheet) => {
        if (!sheet || !sheet.open) {
            return;
        }
        sheet.open = false;
        const summary = sheet.querySelector("summary");
        if (summary) {
            summary.focus();
        }
    };
    document.addEventListener("toggle", (event) => {
        const sheet = event.target;
        if (!sheet.matches || !sheet.matches("[data-call-sheet]") || !sheet.open) {
            return;
        }
        const first = sheet.querySelector(".call-reason:not([disabled])") || sheet.querySelector("[data-call-sheet-close]");
        if (first) {
            first.focus();
        }
    }, true);
    document.addEventListener("click", (event) => {
        const target = event.target;
        if (target.closest && target.closest("[data-call-sheet-close]")) {
            close(target.closest("[data-call-sheet]"));
            return;
        }
        // A tap outside the panel (on the backdrop) closes an open sheet.
        document.querySelectorAll("[data-call-sheet][open]").forEach((sheet) => {
            if (!sheet.querySelector(".call-sheet-panel").contains(target) && !sheet.querySelector("summary").contains(target)) {
                close(sheet);
            }
        });
    });
    document.addEventListener("keydown", (event) => {
        if (event.key === "Escape") {
            document.querySelectorAll("[data-call-sheet][open]").forEach(close);
        }
    });
})();

// UX-G8: takeout name and phone remembered on this phone only
// (W4-R5, UQ4-10). The values typed at checkout wait in this
// tab's sessionStorage and move to localStorage only when the
// done page proves the order went through; the next checkout
// prefills them (never over what is already typed) and shows
// "Saved on this phone · Clear". Nothing is ever submitted by
// this code, and nothing leaves the phone but the normal post.
(() => {
    const SAVED = "timuru-takeout-guest";
    const PENDING = "timuru-takeout-guest-pending";
    const read = (store, key) => {
        try {
            const value = JSON.parse(store.getItem(key) || "null");
            return value && typeof value === "object" ? value : null;
        } catch (e) {
            return null;
        }
    };
    const clean = (value, max) => (typeof value === "string" ? value.trim().slice(0, max) : "");
    document.addEventListener("DOMContentLoaded", () => {
        if (document.querySelector("[data-takeout-done]")) {
            const pending = read(window.sessionStorage, PENDING);
            if (pending) {
                const name = clean(pending.name, 50);
                const phone = clean(pending.phone, 20);
                try {
                    if (name || phone) {
                        window.localStorage.setItem(SAVED, JSON.stringify({ name, phone }));
                    }
                    window.sessionStorage.removeItem(PENDING);
                } catch (e) {
                    // Storage unavailable (private mode): nothing kept.
                }
            }
            return;
        }
        const form = document.querySelector("form[data-remember-guest]");
        if (!form) {
            return;
        }
        const nameInput = form.querySelector("input[name='name']");
        const phoneInput = form.querySelector("input[name='phone']");
        const note = form.querySelector("[data-remember-note]");
        const saved = read(window.localStorage, SAVED);
        if (saved) {
            if (nameInput && !nameInput.value && clean(saved.name, 50)) {
                nameInput.value = clean(saved.name, 50);
            }
            if (phoneInput && !phoneInput.value && clean(saved.phone, 20)) {
                phoneInput.value = clean(saved.phone, 20);
            }
        }
        if (note) {
            note.hidden = !(saved && (clean(saved.name, 50) || clean(saved.phone, 20)));
        }
        form.addEventListener("submit", () => {
            try {
                window.sessionStorage.setItem(PENDING, JSON.stringify({
                    name: nameInput ? nameInput.value : "",
                    phone: phoneInput ? phoneInput.value : "",
                }));
            } catch (e) {
                // Storage unavailable: the order still goes through.
            }
        });
        const clear = form.querySelector("[data-remember-clear]");
        if (clear) {
            clear.addEventListener("click", () => {
                try {
                    window.localStorage.removeItem(SAVED);
                    window.sessionStorage.removeItem(PENDING);
                } catch (e) {
                    // Nothing stored to clear.
                }
                if (nameInput) {
                    nameInput.value = "";
                }
                if (phoneInput) {
                    phoneInput.value = "";
                }
                if (note) {
                    note.hidden = true;
                }
                if (nameInput) {
                    nameInput.focus();
                }
            });
        }
    });
})();

/* Homepage reveal-on-scroll: .rv elements start hidden only
   when this block runs (it adds .motion-ok to the body), so
   no-JS and reduced-motion visitors always see everything. */
(() => {
    const items = document.querySelectorAll(".rv");
    if (!items.length || !("IntersectionObserver" in window)) {
        return;
    }
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
        return;
    }
    document.body.classList.add("motion-ok");
    const io = new IntersectionObserver((entries) => {
        entries.forEach((entry) => {
            if (entry.isIntersecting) {
                entry.target.classList.add("in");
                io.unobserve(entry.target);
            }
        });
    }, { threshold: 0.12 });
    items.forEach((el) => io.observe(el));
})();

/* Comfort pass (GUX-4): a shop notice shows two lines on a
   phone; a tap (or Enter) shows the rest. */
document.querySelectorAll("[data-notice-clamp]").forEach(function (notice) {
    if (notice.scrollHeight <= notice.clientHeight + 1) {
        return;
    }
    notice.setAttribute("tabindex", "0");
    notice.setAttribute("aria-expanded", "false");
    function toggle() {
        var open = notice.classList.toggle("is-open");
        notice.setAttribute("aria-expanded", open ? "true" : "false");
    }
    notice.addEventListener("click", toggle);
    notice.addEventListener("keydown", function (event) {
        if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            toggle();
        }
    });
});

/* Comfort pass (GUX-13): the homepage marquee pauses on a
   button press (WCAG 2.2.2); hover and focus also pause it. */
document.querySelectorAll("[data-marquee-pause]").forEach(function (button) {
    var wrap = button.closest(".home-marquee-wrap");
    button.addEventListener("click", function () {
        var paused = wrap.classList.toggle("is-paused");
        button.setAttribute("aria-pressed", paused ? "true" : "false");
        button.textContent = paused ? button.getAttribute("data-text-play") : button.getAttribute("data-text-pause");
    });
});

/* Homepage dish rows slide left on their own (owner request
   2026-12-26). Only rows marked [data-autoslide] that overflow
   move; a copy of the row's cards is appended so the loop
   wraps without a jump. Hover, touch, focus or a manual
   scroll pauses a row; it resumes 3 s after the visitor lets
   go. Taps are never intercepted. Without JavaScript, or with
   reduced motion, rows stay static and scrollable. A row that
   overflows also shows its "View all" button: it lays every
   dish out in place and stops the slide; "Show less" puts the
   row back. The button shows only while the row overflows. */
(() => {
    const rails = document.querySelectorAll("[data-autoslide]");
    if (!rails.length) {
        return;
    }
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)");
    const SPEED = 35;
    const RESUME_MS = 3000;

    function makeSlider(rail) {
        const state = {
            pos: 0,
            last: 0,
            loop: 0,
            held: 0,
            timer: 0,
            frame: 0,
            stamp: 0,
            visible: false,
            active: false,
            expanded: false,
        };
        const toggle = rail.id
            ? document.querySelector('[data-autoslide-toggle][aria-controls="' + rail.id + '"]')
            : null;
        const toggleBox = toggle ? toggle.closest(".home-row-toggle") || toggle : null;

        function removeClones() {
            rail.querySelectorAll("[data-autoslide-copy]").forEach((el) => el.remove());
        }

        function addClones() {
            const originals = Array.from(rail.children);
            originals.forEach((item) => {
                const copy = item.cloneNode(true);
                copy.setAttribute("data-autoslide-copy", "");
                copy.setAttribute("aria-hidden", "true");
                copy.classList.remove("rv");
                copy.querySelectorAll("[popover]").forEach((el) => el.remove());
                copy.querySelectorAll("[id]").forEach((el) => el.removeAttribute("id"));
                copy.querySelectorAll("[aria-describedby],[aria-labelledby]").forEach((el) => {
                    el.removeAttribute("aria-describedby");
                    el.removeAttribute("aria-labelledby");
                });
                copy.querySelectorAll("button,a,[tabindex]").forEach((el) => el.setAttribute("tabindex", "-1"));
                copy.querySelectorAll("img").forEach((img) => { img.loading = "eager"; });
                rail.appendChild(copy);
            });
            return originals[0];
        }

        function layout() {
            const wasActive = state.active;
            stop();
            removeClones();
            rail.classList.remove("is-autosliding");
            state.active = false;
            if (state.expanded) {
                return;
            }
            const overflows = rail.scrollWidth > rail.clientWidth + 1;
            if (toggleBox) {
                // The button shows only while some dishes are out
                // of view and need scrolling to reach.
                toggleBox.hidden = !overflows;
            }
            if (reduce.matches || !overflows) {
                return;
            }
            const first = addClones();
            const firstCopy = rail.querySelector("[data-autoslide-copy]");
            state.loop = firstCopy.offsetLeft - first.offsetLeft;
            if (state.loop <= 0) {
                removeClones();
                return;
            }
            rail.classList.add("is-autosliding");
            state.active = true;
            state.pos = rail.scrollLeft % state.loop;
            rail.scrollLeft = state.pos;
            state.last = rail.scrollLeft;
            if (wasActive || state.visible) {
                start();
            }
        }

        function step(now) {
            state.frame = 0;
            if (!state.active || state.held || !state.visible) {
                return;
            }
            const dt = state.stamp ? Math.min(now - state.stamp, 50) : 0;
            state.stamp = now;
            state.pos += (SPEED * dt) / 1000;
            if (state.pos >= state.loop) {
                state.pos -= state.loop;
            }
            rail.scrollLeft = state.pos;
            state.last = rail.scrollLeft;
            state.frame = requestAnimationFrame(step);
        }

        function start() {
            if (!state.active || state.held || !state.visible || state.frame) {
                return;
            }
            state.pos = rail.scrollLeft;
            if (state.pos >= state.loop) {
                state.pos -= state.loop;
                rail.scrollLeft = state.pos;
            }
            state.last = rail.scrollLeft;
            state.stamp = 0;
            state.frame = requestAnimationFrame(step);
        }

        function stop() {
            if (state.frame) {
                cancelAnimationFrame(state.frame);
                state.frame = 0;
            }
        }

        function hold() {
            state.held += 1;
            clearTimeout(state.timer);
            stop();
        }

        function release() {
            state.held = Math.max(0, state.held - 1);
            if (!state.held) {
                later();
            }
        }

        function later() {
            clearTimeout(state.timer);
            stop();
            state.timer = setTimeout(start, RESUME_MS);
        }

        rail.addEventListener("pointerenter", (e) => { if (e.pointerType === "mouse") hold(); });
        rail.addEventListener("pointerleave", (e) => { if (e.pointerType === "mouse") release(); });
        rail.addEventListener("pointerdown", (e) => { if (e.pointerType !== "mouse") hold(); });
        ["pointerup", "pointercancel"].forEach((type) => {
            rail.addEventListener(type, (e) => { if (e.pointerType !== "mouse") release(); });
        });
        if (toggle) {
            let press = null;
            let activatedAt = 0;

            function activate() {
                state.expanded = !state.expanded;
                toggle.setAttribute("aria-expanded", state.expanded ? "true" : "false");
                toggle.textContent = state.expanded ? toggle.dataset.labelLess : toggle.dataset.labelMore;
                rail.classList.toggle("is-expanded", state.expanded);
                if (state.expanded) {
                    rail.scrollLeft = 0;
                }
                layout();
                if (!state.expanded) {
                    const top = rail.getBoundingClientRect().top;
                    if (top < 0) {
                        rail.scrollIntoView({ block: "center" });
                    }
                }
            }

            // A tap that lands while the page is still gliding can
            // end off the button through no fault of the visitor:
            // the press starts on the button, the page moves under
            // the finger, the release misses it, and no click ever
            // fires. Count the tap on release instead when the
            // finger itself barely moved; a scroll drag moves the
            // finger far, so scrolls that start on the button
            // never toggle the row.
            toggle.addEventListener("pointerdown", (e) => {
                if (e.pointerType === "mouse") {
                    return;
                }
                press = { id: e.pointerId, x: e.clientX, y: e.clientY };
            });
            window.addEventListener("pointerup", (e) => {
                if (!press || e.pointerId !== press.id) {
                    return;
                }
                const moved = Math.hypot(e.clientX - press.x, e.clientY - press.y);
                press = null;
                if (moved <= 12) {
                    activatedAt = Date.now();
                    activate();
                }
            });
            window.addEventListener("pointercancel", (e) => {
                if (press && e.pointerId === press.id) {
                    press = null;
                }
            });
            toggle.addEventListener("click", () => {
                if (Date.now() - activatedAt < 700) {
                    return;
                }
                activate();
            });
        }

        let keyboardHold = false;
        rail.addEventListener("focusin", (e) => {
            let keyboard = false;
            try { keyboard = e.target.matches(":focus-visible"); } catch (_) { keyboard = false; }
            if (keyboard && !keyboardHold) {
                keyboardHold = true;
                hold();
            }
        });
        rail.addEventListener("focusout", (e) => {
            if (keyboardHold && !rail.contains(e.relatedTarget)) {
                keyboardHold = false;
                release();
            }
        });
        rail.addEventListener("scroll", () => {
            if (state.active && Math.abs(rail.scrollLeft - state.last) > 1) {
                state.last = rail.scrollLeft;
                if (!state.held) {
                    later();
                }
            }
        }, { passive: true });

        if ("IntersectionObserver" in window) {
            new IntersectionObserver((entries) => {
                state.visible = entries[entries.length - 1].isIntersecting;
                if (state.visible) {
                    start();
                } else {
                    stop();
                }
            }).observe(rail);
        } else {
            state.visible = true;
        }

        let width = rail.clientWidth;
        if ("ResizeObserver" in window) {
            new ResizeObserver(() => {
                if (rail.clientWidth !== width) {
                    width = rail.clientWidth;
                    layout();
                }
            }).observe(rail);
        }
        reduce.addEventListener("change", layout);
        layout();
    }

    const go = () => rails.forEach(makeSlider);
    if (document.readyState === "complete") {
        go();
    } else {
        window.addEventListener("load", go, { once: true });
    }
})();

/* "Our menu": a category's dish count expands its dishes in
   place (owner request 2026-12-26), one category at a time.
   On a static grid the open list sits in a full-width slot
   right after the tapped card's row; where the row slides (or
   is laid out by View all) it sits right after the row, so the
   sliding row's own cards are never touched. The tapped
   control is kept still on screen while lists swap. Without
   JavaScript each count is a link to its list's anchor. */
(() => {
    const grid = document.getElementById("menu-row");
    const box = document.querySelector(".home-cat-lists");
    if (!grid || !box) {
        return;
    }
    const section = grid.closest("section") || document;
    let openId = null;
    let slot = null;
    let replaceTimer = 0;

    box.classList.add("js-cats");
    box.querySelectorAll(".home-cat-list-foot").forEach((foot) => { foot.hidden = false; });

    function controls(id) {
        return section.querySelectorAll('[data-cat-toggle="' + id + '"]');
    }

    function originalCard(id) {
        const control = grid.querySelector('li:not([data-autoslide-copy]) > * [data-cat-toggle="' + id + '"]')
            || grid.querySelector('li:not([data-autoslide-copy]) [data-cat-toggle="' + id + '"]');
        return control ? control.closest("li") : null;
    }

    function listOf(id) {
        return document.getElementById("dishes-" + id);
    }

    function setState(id, open) {
        controls(id).forEach((control) => {
            control.setAttribute("aria-expanded", open ? "true" : "false");
            const card = control.closest("li");
            if (card) {
                card.classList.toggle("is-open", open);
            }
        });
    }

    function staticGrid() {
        if (grid.classList.contains("is-autosliding") || grid.classList.contains("is-expanded")) {
            return false;
        }
        return getComputedStyle(grid).gridAutoFlow.indexOf("row") === 0
            && grid.scrollWidth <= grid.clientWidth + 1;
    }

    function unplace() {
        if (slot) {
            const list = slot.firstElementChild;
            if (list) {
                box.appendChild(list);
            }
            slot.remove();
            slot = null;
        }
    }

    function place(id) {
        unplace();
        const list = listOf(id);
        const card = originalCard(id);
        if (!list || !card || !staticGrid()) {
            return;
        }
        let last = card;
        let next = card.nextElementSibling;
        while (next && next.offsetTop === card.offsetTop) {
            last = next;
            next = next.nextElementSibling;
        }
        slot = document.createElement("li");
        slot.className = "home-cat-slot";
        slot.setAttribute("role", "none");
        slot.appendChild(list);
        last.after(slot);
    }

    function keepStill(anchor, change) {
        const before = anchor ? anchor.getBoundingClientRect().top : 0;
        change();
        if (anchor && anchor.isConnected) {
            const shift = anchor.getBoundingClientRect().top - before;
            if (Math.abs(shift) > 1) {
                window.scrollBy({ top: shift, left: 0, behavior: "instant" });
            }
        }
    }

    function close(id) {
        const list = listOf(id);
        if (list) {
            list.classList.remove("is-open");
        }
        setState(id, false);
        unplace();
        if (openId === id) {
            openId = null;
        }
    }

    function open(id) {
        const list = listOf(id);
        if (!list) {
            return;
        }
        place(id);
        list.classList.add("is-open");
        setState(id, true);
        openId = id;
    }

    function toggle(id, anchor) {
        keepStill(anchor, () => {
            const wasOpen = openId === id;
            if (openId !== null) {
                close(openId);
            }
            if (!wasOpen) {
                open(id);
            }
        });
    }

    section.querySelectorAll("[data-cat-toggle]").forEach((control) => {
        const id = control.getAttribute("data-cat-toggle");
        control.setAttribute("role", "button");
        control.setAttribute("aria-controls", "dishes-" + id);
        control.setAttribute("aria-expanded", "false");
    });

    section.addEventListener("click", (e) => {
        const control = e.target.closest("[data-cat-toggle]");
        if (control) {
            e.preventDefault();
            toggle(control.getAttribute("data-cat-toggle"), control);
            return;
        }
        const shut = e.target.closest("[data-cat-close]");
        if (shut) {
            const id = shut.getAttribute("data-cat-close");
            const card = originalCard(id);
            close(id);
            if (card && card.getBoundingClientRect().top < 0) {
                card.scrollIntoView({ block: "nearest" });
            }
            const control = card ? card.querySelector("[data-cat-toggle]") : null;
            if (control) {
                control.focus({ preventScroll: true });
            }
        }
    });

    section.addEventListener("keydown", (e) => {
        const control = e.target.closest("[data-cat-toggle]");
        if (control && (e.key === " " || e.key === "Spacebar")) {
            e.preventDefault();
            toggle(control.getAttribute("data-cat-toggle"), control);
        }
    });

    // A width change can turn the grid into a sliding row: the
    // open list leaves the grid at once (before the row lays
    // itself out again) and returns to the right place after.
    window.addEventListener("resize", () => {
        if (openId === null) {
            return;
        }
        unplace();
        clearTimeout(replaceTimer);
        replaceTimer = setTimeout(() => {
            if (openId !== null) {
                place(openId);
            }
        }, 200);
    });

    // View all / Show less re-lays the row: keep the open list
    // outside it while that happens.
    document.addEventListener("click", (e) => {
        if (openId !== null && e.target.closest('[data-autoslide-toggle][aria-controls="menu-row"]')) {
            unplace();
        }
    }, true);

    function fromHash() {
        const match = /^#dishes-(\d+)$/.exec(location.hash);
        if (match && listOf(match[1]) && openId !== match[1]) {
            if (openId !== null) {
                close(openId);
            }
            open(match[1]);
        }
    }
    if (document.readyState === "complete") {
        fromHash();
    } else {
        window.addEventListener("load", fromHash, { once: true });
    }
})();
