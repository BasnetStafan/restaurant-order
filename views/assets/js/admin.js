// Back office interactions (vanilla JS, like every script in
// this app). Jobs: native confirmations for destructive
// admin actions (logout, a counter payment, a menu price
// change, deactivating a staff account), multiple-click
// proofing for form posts, the sidebar collapse, the
// sidebar menu search, the searchable combobox pickers,
// the shared unsaved-changes guard for editor forms, and
// the CSRF-header upload forms. (The EC store's product,
// variant, coupon, campaign and hero editors that this
// file was ported from were removed in Stage 3 Batch 9:
// their markup never existed in this app.)

// Native confirmation dialogs, wired by form action/class the
// same way app.js wires the storefront's confirmations: the
// browser's own dialog keeps the pattern script-light and
// impossible to half-dismiss.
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

document.addEventListener("submit", (event) => {
    const form = event.target;
    const confirmations = [
        [".admin-logout-form", "Log out?"],
    ];
    for (const [selector, message] of confirmations) {
        if (form.matches(selector) && !window.confirm(message)) {
            event.preventDefault();
            return;
        }
    }
    // A counter payment records real money: confirm before
    // recording, naming the method chosen in the form and
    // the amount the counter will actually record (the
    // bill minus what a phone payment already covers).
    // Changing a menu price affects every future order:
    // confirm when the price actually changes, naming both
    // prices (orders already placed keep theirs).
    if (form.matches(".price-change-form")) {
        const price = form.querySelector("[name=price_yen]");
        const original = form.dataset.originalPrice || "";
        if (price && original !== "" && price.value.trim() !== original) {
            const message = `Change the price from \u00a5${original} to \u00a5${price.value.trim()}? Orders already placed keep their price.`;
            if (!window.confirm(message)) {
                event.preventDefault();
                return;
            }
        }
    }
    // Deactivating a staff account locks a person out:
    // confirm when an active account's Active box was
    // unticked in this submit.
    if (form.matches(".staff-status-form")) {
        const box = form.querySelector("[name=is_active]");
        if (form.dataset.wasActive === "true" && box && !box.checked) {
            if (!window.confirm("Deactivate this staff account? They will no longer be able to sign in.")) {
                event.preventDefault();
                return;
            }
        }
    }
    if (form.matches(".counter-payment-form")) {
        const methodField = form.querySelector("[name=method]");
        const method = methodField && methodField.value === "card_external"
            ? "card (external terminal)"
            : "cash";
        const amount = form.dataset.amount || "";
        if (!window.confirm(`Record a ${method} payment of ${amount}?`)) {
            event.preventDefault();
            return;
        }
    }
});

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
    setTimeout(() => {
        form.querySelectorAll("button[type=submit], input[type=submit]").forEach((b) => {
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
    document.querySelectorAll("form[data-unsaved-guard]").forEach((form) => {
        if (form.querySelector("fieldset[data-readonly]")) return;
        const note = form.querySelector("[data-unsaved-note]");
        let dirty = false;
        let submitting = false;
        const mark = () => {
            dirty = true;
            if (note) note.hidden = false;
        };
        const markUnlessSearch = (event) => {
            if (event.target.closest("[data-combobox-input], [data-tag-search]")) {
                return;
            }
            mark();
        };
        form.addEventListener("input", markUnlessSearch);
        form.addEventListener("change", mark);
        form.addEventListener("submit", () => {
            submitting = true;
        });
        window.addEventListener("beforeunload", (event) => {
            if (dirty && !submitting) {
                event.preventDefault();
            }
        });
    });
})();



// Sidebar collapse: the toggle hides the whole sidebar for a
// wider work area and the floating corner button brings it
// back; the choice persists per browser. Without a stored
// choice the sidebar starts open, as it always has.
(() => {
    const sidebar = document.querySelector("[data-admin-sidebar]");
    if (!sidebar) {
        return;
    }
    const buttons = document.querySelectorAll("[data-nav-toggle]");
    const KEY = "admin-sidebar-collapsed";
    const apply = (collapsed) => {
        sidebar.classList.toggle("is-collapsed", collapsed);
        buttons.forEach((button) => {
            if (button.classList.contains("admin-nav-open")) {
                button.hidden = !collapsed;
            }
            if (button.classList.contains("admin-nav-toggle")) {
                button.setAttribute("aria-expanded", collapsed ? "false" : "true");
                button.textContent = collapsed ? "Open menu" : "Close menu";
            }
        });
    };
    let collapsed = false;
    try {
        collapsed = window.localStorage.getItem(KEY) === "1";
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
    document.querySelectorAll("[data-combobox]").forEach((wrap) => {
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
        wrap.appendChild(list);
        input.setAttribute("role", "combobox");
        input.setAttribute("aria-haspopup", "listbox");
        input.setAttribute("aria-expanded", "false");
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
            if (!items.length) {
                const li = document.createElement("li");
                li.className = "admin-combobox-empty";
                li.textContent = "該当する項目がありません";
                list.appendChild(li);
                return;
            }
            items.forEach((o) => {
                const li = document.createElement("li");
                const btn = document.createElement("button");
                btn.type = "button";
                btn.className = "admin-combobox-option";
                btn.textContent = o.label;
                btn.dataset.value = o.value;
                btn.setAttribute("role", "option");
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
    });
})();








// ------------------------------------------------------------------
// Restaurant addition (bring-in pass, 2026-11-14): multipart
// forms marked data-csrf-header (the menu-item image upload)
// submit via fetch with the token in the x-csrf-token header -
// the CSRF middleware's upload contract, the same pattern as
// the product image upload above. The body is never the token
// carrier for multipart. The server's answer (a redirect to
// the edit page, or the edit page re-rendered with the
// refusal) replaces the current document, so the plain-form
// behaviour, including per-field errors, is preserved exactly.
// ------------------------------------------------------------------
(() => {
    document.querySelectorAll("form[data-csrf-header]").forEach((form) => {
        form.addEventListener("submit", async (event) => {
            event.preventDefault();
            const tokenInput = form.querySelector('input[name="csrf_token"]');
            // The document-level multiple-click guard skips
            // this form (its submit is already prevented), so
            // the upload disables its own submitter for the
            // duration of the fetch (U10) — a slow 20 MB
            // upload must not be submittable twice.
            const submitters = form.querySelectorAll("button[type=submit], input[type=submit]");
            submitters.forEach((b) => { b.disabled = true; });
            try {
                const response = await fetch(form.action, {
                    method: "POST",
                    headers: {
                        "x-csrf-token": tokenInput ? tokenInput.value : "",
                    },
                    body: new FormData(form),
                });
                const html = await response.text();
                document.open();
                document.write(html);
                document.close();
            } catch (error) {
                form.submit();
            } finally {
                submitters.forEach((b) => { b.disabled = false; });
            }
        });
    });
})();

// The counter payment form live change readout: while
// staff type the tendered amount, show the change to hand
// back (tendered minus the amount the counter will
// record). Display only — the server computes and stores
// the authoritative change on the payment itself.
document.querySelectorAll(".counter-payment-form").forEach(function (form) {
    const tendered = form.querySelector("[name=tendered_yen]");
    const method = form.querySelector("[name=method]");
    const readout = form.querySelector("[data-change-readout]");
    const amount = form.querySelector("[data-change-amount]");
    if (!tendered || !method || !readout || !amount) {
        return;
    }
    const collect = parseInt(form.dataset.collectYen || "0", 10);
    function update() {
        const tenderedYen = parseInt(tendered.value, 10);
        const change = tenderedYen - collect;
        if (method.value === "cash" && !Number.isNaN(tenderedYen) && change > 0) {
            amount.textContent = "\u00a5" + change.toLocaleString("en-US");
            readout.hidden = false;
        } else {
            readout.hidden = true;
        }
    }
    tendered.addEventListener("input", update);
    method.addEventListener("change", update);
    update();
});
