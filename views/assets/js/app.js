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
        var toast = document.createElement("div");
        toast.className = "toast";
        toast.setAttribute("role", "status");
        var text = document.createElement("span");
        text.className = "toast-text";
        text.textContent = region.dataset.errorMessage || "通信に失敗しました。時間をおいて再度お試しください。";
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
    document.addEventListener("htmx:sendError", showErrorToast);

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
