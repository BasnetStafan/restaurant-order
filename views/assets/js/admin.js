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
// Print buttons (the table QR sheet, F-7): a plain
// window.print() behind a data hook, so no inline handler
// is needed under the CSP.
document.addEventListener("click", (event) => {
    const button = event.target.closest("[data-print-page]");
    if (button) {
        window.print();
    }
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
            const message = `Change the price from \uFFE5${original} to \uFFE5${price.value.trim()}? Orders already placed keep their price.`;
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
                button.textContent = collapsed ? "Open menu" : "Close menu";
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
                li.textContent = "No matching items";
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
            amount.textContent = "\uFFE5" + change.toLocaleString("en-US");
            readout.hidden = false;
        } else {
            readout.hidden = true;
        }
    }
    tendered.addEventListener("input", update);
    method.addEventListener("change", update);
    update();
});

// Register slip tabs + menu view modes (full AirREGI
// register, 2026-12-02): the slip's Receipt info / Order
// list tabs, and the menu toolbar's Tile / List / Search /
// Custom item modes with a live name filter. Progressive
// enhancement throughout: with no JS the order list, the
// tile grid and the custom item details all stay reachable,
// and every action remains the server form it always was.
(() => {
    const slipTabs = Array.from(document.querySelectorAll("[data-slip-tab]"));
    if (slipTabs.length) {
        const panels = Array.from(document.querySelectorAll("[data-slip-panel]"));
        slipTabs.forEach((tab) => {
            tab.addEventListener("click", () => {
                const key = tab.getAttribute("data-slip-tab");
                slipTabs.forEach((other) =>
                    other.classList.toggle("is-active", other === tab)
                );
                panels.forEach((panel) => {
                    panel.hidden = panel.getAttribute("data-slip-panel") !== key;
                });
            });
        });
    }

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
                const hit =
                    !needle || el.getAttribute("data-name").toLowerCase().includes(needle);
                el.hidden = !hit;
                if (hit) {
                    anyVisible = true;
                }
            });
            panel.hidden = needle !== "" && !anyVisible;
        });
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
    if (!total || !panel) {
        return;
    }
    const bar = document.createElement("a");
    bar.className = "register-sp-bar";
    bar.href = "#current-order";
    const label = document.createElement("span");
    label.textContent = "Current order";
    const amount = document.createElement("strong");
    amount.textContent = total.textContent.replace(/^Total\s*/, "");
    bar.append(label, amount);
    document.body.appendChild(bar);
    document.body.classList.add("has-sp-bar");
})();

// Tendered-amount numpad (AirREGI image pass, 2026-12-02):
// the payment screens in the reference images key the
// tendered amount on a big numpad beside the total. This
// builds one beside the counter payment form's tendered
// field. It only types into the existing input and fires
// the same input event a keyboard does, so the change
// readout and the submit path are untouched. Presentation
// only; with no JS the plain input remains.
(() => {
    const form = document.querySelector(".counter-payment-form");
    if (!form) {
        return;
    }
    const input = form.querySelector("input[name='tendered_yen']");
    if (!input || input.type === "hidden") {
        return;
    }
    const keys = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "00", "0", "del", "C", "1000", "10000"];
    const pad = document.createElement("div");
    pad.className = "tender-numpad";
    pad.setAttribute("aria-label", "Tendered amount keypad");
    const apply = (next) => {
        input.value = next;
        input.dispatchEvent(new Event("input", { bubbles: true }));
    };
    keys.forEach((key) => {
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = key === "del" ? "\u232B" : key;
        button.addEventListener("click", () => {
            const digits = (input.value || "").replace(/[^0-9]/g, "");
            if (key === "C") {
                apply("");
            } else if (key === "del") {
                apply(digits.slice(0, -1));
            } else if (key === "1000" || key === "10000") {
                apply(key);
            } else {
                const next = (digits + key).replace(/^0+(?=\d)/, "").slice(0, 9);
                apply(next);
            }
            input.focus({ preventScroll: true });
        });
        pad.appendChild(button);
    });
    input.insertAdjacentElement("afterend", pad);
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
        if (!option.value) return;
        const perms = (option.getAttribute("data-perms") || "")
            .split(",")
            .filter(Boolean);
        document
            .querySelectorAll('input[type="checkbox"][name^="perm_"]')
            .forEach((box) => {
                box.checked = perms.includes(box.name.slice("perm_".length));
            });
    });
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
// button clones the last editable category row, clears it,
// and renumbers its fields so the one-save POST picks the
// new row up as a create.
(() => {
    const button = document.querySelector("[data-cat-add]");
    if (!button) {
        return;
    }
    const form = button.closest("form");
    const countInput = form ? form.querySelector("[data-cat-count]") : null;
    if (!form || !countInput) {
        return;
    }
    button.addEventListener("click", () => {
        const rows = form.querySelectorAll(".cat-row:not(.cat-row-system)");
        if (rows.length === 0) {
            return;
        }
        const source = rows[rows.length - 1];
        const clone = source.cloneNode(true);
        const next = parseInt(countInput.value, 10) || rows.length;
        clone.classList.remove("cat-row-child");
        clone.querySelectorAll("[name]").forEach((field) => {
            field.name = field.name.replace(/row_\d+_/, "row_" + next + "_");
            if (field.type === "checkbox") {
                field.checked = false;
            } else if (field.tagName === "SELECT") {
                field.selectedIndex = 0;
            } else {
                field.value = "";
            }
        });
        clone.querySelectorAll("input[type=hidden]").forEach((field) => field.remove());
        const badge = clone.querySelector(".menu-scheduled-badge");
        if (badge) {
            badge.remove();
        }
        const cells = clone.querySelectorAll("td");
        if (cells.length > 0) {
            cells[cells.length - 1].innerHTML = "";
        }
        source.parentNode.appendChild(clone);
        countInput.value = String(next + 1);
        const nameField = clone.querySelector("input[type=text]");
        if (nameField) {
            nameField.focus();
        }
    });
})();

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
        const active = document.activeElement;
        if (active && region.contains(active) &&
            /^(INPUT|TEXTAREA|SELECT)$/.test(active.tagName)) {
            event.preventDefault();
            return;
        }
        if (region.querySelector("details[open]")) {
            event.preventDefault();
        }
    });
})();

// Branch switch with a slip on screen (audit §2): the header
// branch select normally submits on change via its inline
// handler; when a register slip with lines is open, ask first.
// The capture-phase listener runs before the inline handler,
// so on this path the attribute comes off and this handler
// owns the submit.
(() => {
    const select = document.getElementById("admin-branch-select");
    if (!select) {
        return;
    }
    let current = select.value;
    document.addEventListener("change", (event) => {
        if (event.target !== select) {
            return;
        }
        if (!document.querySelector("[data-slip-active]")) {
            current = select.value;
            return;
        }
        select.removeAttribute("onchange");
        const slipBranch = document.querySelector("[data-slip-active]").getAttribute("data-slip-active");
        const target = select.options[select.selectedIndex];
        const message = "Switch to " + (target ? target.textContent.trim() : "another branch") +
            "? The slip you are entering belongs to " + slipBranch + " and stays there.";
        if (window.confirm(message)) {
            current = select.value;
            select.form.submit();
        } else {
            select.value = current;
        }
    }, true);
})();

// KDS portrait tabs (N2): the columns container carries the
// active tab; buttons live inside the swapped fragment, so
// clicks are delegated.
document.addEventListener("click", (event) => {
    const button = event.target.closest ? event.target.closest("[data-kds-tab-button]") : null;
    if (!button) {
        return;
    }
    const columns = document.querySelector(".kds-columns");
    if (!columns) {
        return;
    }
    columns.setAttribute("data-kds-tab", button.getAttribute("data-kds-tab-button"));
    columns.querySelectorAll("[data-kds-tab-button]").forEach((other) => {
        other.classList.toggle("is-active", other === button);
    });
    document.querySelectorAll(".kds-tabs [data-kds-tab-button]").forEach((other) => {
        other.classList.toggle("is-active", other.getAttribute("data-kds-tab-button") === button.getAttribute("data-kds-tab-button"));
    });
});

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
    const tendered = event.target;
    if (!tendered.matches || !tendered.matches("[name='tendered_yen']")) {
        return;
    }
    const form = tendered.closest(".counter-payment-form, .service-pickup-form");
    if (!form) {
        return;
    }
    const readout = form.querySelector("[data-change-readout]");
    const amount = form.querySelector("[data-change-amount]");
    if (!readout || !amount) {
        return;
    }
    const method = form.querySelector("[name='method']");
    const collect = parseInt(form.dataset.collectYen || "0", 10);
    const tenderedYen = parseInt(tendered.value, 10);
    const change = tenderedYen - collect;
    if ((!method || method.value === "cash") && !Number.isNaN(tenderedYen) && change > 0) {
        amount.textContent = "\uFFE5" + change.toLocaleString("en-US");
        readout.hidden = false;
    } else {
        readout.hidden = true;
    }
});

// Home menu search (audit §5.1): a query swaps in the results
// region and hides the category index; clearing restores it.
document.addEventListener("input", (event) => {
    const input = event.target;
    if (!input.matches || !input.matches("[data-home-search]")) {
        return;
    }
    const results = document.getElementById("home-search-results");
    const categories = document.getElementById("home-categories");
    if (!results || !categories) {
        return;
    }
    const hasQuery = input.value.trim() !== "";
    results.hidden = !hasQuery;
    categories.hidden = hasQuery;
});

// Categories sheet: up/down order buttons swap the two
// rows' order values and move the row, and the delete
// button asks with the category's name before ticking
// its (hidden) delete box and saving the sheet. The
// bulk-save endpoint stays the one writer.
document.addEventListener("click", (event) => {
    const move = event.target.closest ? event.target.closest("[data-cat-move]") : null;
    if (move) {
        const row = move.closest("tr");
        const other = parseInt(move.dataset.catMove, 10) < 0
            ? row.previousElementSibling
            : row.nextElementSibling;
        if (!row || !other) {
            return;
        }
        const mine = row.querySelector('input[name$="_order"]');
        const theirs = other.querySelector('input[name$="_order"]');
        if (mine && theirs) {
            const swap = mine.value;
            mine.value = theirs.value;
            theirs.value = swap;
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
        if (window.confirm('Delete category "' + name + '"? Saving the sheet applies it.')) {
            box.checked = true;
            form.requestSubmit();
        }
    }
});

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
