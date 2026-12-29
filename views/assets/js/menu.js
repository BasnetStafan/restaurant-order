// Menu behaviour (customer surface): quantity steppers,
// live search filter, category-tab scroll-spy. Vanilla JS,
// frontend-owned - the server contracts (field names,
// routes) are untouched, and every feature degrades to
// the plain server-rendered page without JS.
(function () {
  "use strict";

  // Quantity steppers: the buttons adjust the sibling
  // input (the field name and range are the form's own).
  document.querySelectorAll(".qty-stepper").forEach(function (stepper) {
    var input = stepper.querySelector(".qty-input");
    if (!input) {
      return;
    }
    stepper.querySelectorAll("[data-step]").forEach(function (button) {
      button.addEventListener("click", function () {
        var step = parseInt(button.getAttribute("data-step"), 10) || 0;
        var min = parseInt(input.getAttribute("min"), 10) || 1;
        var max = parseInt(input.getAttribute("max"), 10) || 99;
        var value = (parseInt(input.value, 10) || min) + step;
        input.value = Math.max(min, Math.min(max, value));
      });
    });
  });

  // Live search and the tag chips (UX-G2, UQ5-7): a card shows
  // when its name matches the search AND it passes every
  // pressed chip. "Vegetarian" keeps vegetarian items; "No X"
  // keeps items whose allergens are checked and do not include
  // X, so an unchecked item never passes an allergen chip.
  // Sections with nothing left hide; the right empty note shows.
  var search = document.querySelector("[data-menu-search]");
  var chips = Array.prototype.slice.call(
    document.querySelectorAll("[data-filter-chip]")
  );
  if (search || chips.length) {
    var cards = Array.prototype.slice.call(
      document.querySelectorAll("[data-menu-card]")
    );
    var sections = Array.prototype.slice.call(
      document.querySelectorAll("[data-menu-section]")
    );
    var emptyNote = document.querySelector("[data-search-empty]");
    var filterEmpty = document.querySelector("[data-filter-empty]");
    var passesChips = function (card, active) {
      var tags = (card.getAttribute("data-tags") || "").split(" ");
      var checked = card.hasAttribute("data-allergens-checked");
      return active.every(function (key) {
        if (key === "vegetarian") {
          return tags.indexOf("vegetarian") !== -1;
        }
        if (key.indexOf("no-") === 0) {
          return checked && tags.indexOf(key.slice(3)) === -1;
        }
        return true;
      });
    };
    var apply = function () {
      var q = search ? search.value.trim().toLowerCase() : "";
      var active = chips
        .filter(function (chip) {
          return chip.getAttribute("aria-pressed") === "true";
        })
        .map(function (chip) {
          return chip.getAttribute("data-filter-chip");
        });
      var visible = 0;
      cards.forEach(function (card) {
        var hit =
          (!q ||
            (card.getAttribute("data-name") || "").toLowerCase().indexOf(q) !== -1) &&
          passesChips(card, active);
        card.style.display = hit ? "" : "none";
        if (hit) {
          visible += 1;
        }
      });
      sections.forEach(function (section) {
        var any = Array.prototype.some.call(
          section.querySelectorAll("[data-menu-card]"),
          function (card) {
            return card.style.display !== "none";
          }
        );
        section.style.display = any ? "" : "none";
      });
      if (emptyNote) {
        emptyNote.hidden = visible !== 0 || active.length > 0;
      }
      if (filterEmpty) {
        filterEmpty.hidden = visible !== 0 || active.length === 0;
      }
    };
    if (search) {
      search.addEventListener("input", apply);
    }
    chips.forEach(function (chip) {
      chip.addEventListener("click", function () {
        var on = chip.getAttribute("aria-pressed") === "true";
        chip.setAttribute("aria-pressed", on ? "false" : "true");
        apply();
      });
    });
    document.addEventListener("click", function (event) {
      var target = event.target;
      if (!target.closest) {
        return;
      }
      if (target.closest("[data-filter-clear]")) {
        chips.forEach(function (chip) {
          chip.setAttribute("aria-pressed", "false");
        });
        if (search) {
          search.value = "";
        }
        apply();
      }
    });
  }

  // "+n" on a card opens the allergen guide (UX-G2).
  document.addEventListener("click", function (event) {
    var target = event.target;
    if (!target.closest || !target.closest("[data-open-legend]")) {
      return;
    }
    var legend = document.querySelector("[data-tag-legend]");
    if (legend) {
      legend.open = true;
    }
  });

  // Sticky offsets: the header's height varies (it wraps
  // on phones), so measure it and pin the tab bar right
  // under it; sections get the matching scroll margin so
  // tab jumps land clear of both bars.
  var header = document.querySelector(".site-header");
  var tabsBar = document.querySelector("[data-menu-tabs]");
  function pinOffsets() {
    var headerH = header ? header.offsetHeight : 0;
    var tabsH = tabsBar ? tabsBar.offsetHeight : 0;
    if (tabsBar) {
      tabsBar.style.top = headerH + "px";
    }
    document
      .querySelectorAll("[data-menu-section]")
      .forEach(function (section) {
        section.style.scrollMarginTop = headerH + tabsH + 8 + "px";
      });
  }
  pinOffsets();
  window.addEventListener("resize", pinOffsets);

  // Category tabs: scroll-spy highlights the tab of the
  // section currently in view.
  var tabs = tabsBar;
  if (tabs && "IntersectionObserver" in window) {
    var links = {};
    tabs.querySelectorAll(".menu-tab").forEach(function (link) {
      links[(link.getAttribute("href") || "").slice(1)] = link;
    });
    // Keep the active tab visible: whenever a tab becomes
    // active (a tap, or the scroll-spy following the page),
    // centre it in the strip by scrolling the strip itself
    // horizontally - the page is never scrolled by this,
    // and the customer's own strip scrolling is left alone
    // between activations.
    var reduceMotion = window.matchMedia
      ? window.matchMedia("(prefers-reduced-motion: reduce)").matches
      : false;
    function centreTab(link) {
      var stripRect = tabs.getBoundingClientRect();
      var linkRect = link.getBoundingClientRect();
      var target =
        tabs.scrollLeft +
        (linkRect.left - stripRect.left) -
        (tabs.clientWidth - linkRect.width) / 2;
      tabs.scrollTo({
        left: Math.max(0, target),
        behavior: reduceMotion ? "auto" : "smooth",
      });
    }
    var observer = new IntersectionObserver(
      function (entries) {
        entries.forEach(function (entry) {
          if (!entry.isIntersecting) {
            return;
          }
          tabs.querySelectorAll(".menu-tab").forEach(function (link) {
            link.classList.remove("is-active");
          });
          var link = links[entry.target.id];
          if (link) {
            link.classList.add("is-active");
            centreTab(link);
          }
        });
      },
      { rootMargin: "-30% 0px -60% 0px" }
    );
    tabs.querySelectorAll(".menu-tab").forEach(function (link) {
      link.addEventListener("click", function () {
        centreTab(link);
      });
    });
    document
      .querySelectorAll("[data-menu-section]")
      .forEach(function (section) {
        observer.observe(section);
      });
  }
})();

// Cart line steppers (usage build 2026-12-04): the - / + buttons
// are submit buttons; adjust the line's quantity input on click
// (clamped to the cart contract 0..20, where 0 removes the line)
// and let the form's own submit re-total the cart, exactly like
// the register slip's steppers. Without JS the number input plus
// the Update button still work.
document.addEventListener("click", function (event) {
    var button = event.target.closest ? event.target.closest(".cart-line-form [data-qty-step]") : null;
    if (!button || button.disabled) {
        return;
    }
    var form = button.closest(".cart-line-form");
    var input = form ? form.querySelector("input[name='quantity']") : null;
    if (!input) {
        return;
    }
    var step = parseInt(button.getAttribute("data-qty-step"), 10) || 0;
    var current = parseInt(input.value, 10);
    var base = isNaN(current) ? (parseInt(input.defaultValue, 10) || 0) : current;
    input.value = String(Math.min(20, Math.max(0, base + step)));
});

// Item detail modal (Item 26): with JS, a menu card's photo
// or title opens the item in a modal over the menu instead of
// navigating. The detail page stays the single source of
// truth — the modal fetches the page and lifts its detail
// blocks (photo, price, chips, options, stepper, note, add
// form) — so deep links and the no-JS path are untouched.
// The add posts with the htmx fragment contract, and the
// returned cart bar / badge / toast fragments are swapped in
// exactly as the card quick-add's response updates them.
(function () {
    "use strict";
    var backdrop = document.querySelector("[data-item-modal]");
    if (!backdrop) {
        return;
    }
    var modalBody = backdrop.querySelector("[data-modal-body]");
    var closeBtn = backdrop.querySelector("[data-modal-close]");
    var lastTrigger = null;
    // Read before any swap: the server's toast region does not
    // carry this text.
    var toastRegion = document.getElementById("toast-region");
    var failedText = (toastRegion && toastRegion.dataset.errorMessage) || "";

    // GUX-7: while the sheet is open the page behind it is
    // inert, and Tab cycles inside the sheet. GBUG-5: the
    // sheet owns one history entry, so Back closes it
    // instead of leaving the menu.
    var behind = function () {
        return Array.prototype.filter.call(document.body.children, function (el) {
            return el !== backdrop && el.tagName !== "SCRIPT";
        });
    };

    function openModal() {
        backdrop.hidden = false;
        document.body.classList.add("modal-open");
        behind().forEach(function (el) { el.inert = true; });
        if (!(history.state && history.state.itemSheet)) {
            try { history.pushState({ itemSheet: true }, ""); } catch (e) { /* history unavailable */ }
        }
        if (closeBtn) {
            closeBtn.focus();
        }
    }

    function closeModal(fromHistory) {
        if (backdrop.hidden) {
            return;
        }
        backdrop.hidden = true;
        document.body.classList.remove("modal-open");
        behind().forEach(function (el) { el.inert = false; });
        modalBody.innerHTML = "";
        if (fromHistory !== true && history.state && history.state.itemSheet) {
            history.back();
        }
        if (lastTrigger && lastTrigger.focus) {
            lastTrigger.focus();
        }
        lastTrigger = null;
    }

    window.addEventListener("popstate", function () {
        if (!backdrop.hidden) {
            closeModal(true);
        }
    });

    backdrop.addEventListener("keydown", function (event) {
        if (event.key !== "Tab") {
            return;
        }
        var focusable = Array.prototype.filter.call(
            backdrop.querySelectorAll("a[href], button:not([disabled]), input:not([disabled]):not([type=hidden]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])"),
            function (el) { return el.offsetParent !== null || el === document.activeElement; }
        );
        if (!focusable.length) {
            return;
        }
        var first = focusable[0];
        var last = focusable[focusable.length - 1];
        if (event.shiftKey && document.activeElement === first) {
            event.preventDefault();
            last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
            event.preventDefault();
            first.focus();
        }
    });

    function swapFragment(doc, id) {
        var fresh = doc.getElementById(id);
        var current = document.getElementById(id);
        if (fresh && current) {
            current.replaceWith(document.importNode(fresh, true));
        }
    }

    // The reason an add did not go through, at the top of the
    // sheet's form.
    function showAddRefusal(form, text) {
        var note = form.querySelector(".form-error[data-add-refusal]");
        if (!note) {
            note = document.createElement("p");
            note.className = "form-error";
            note.setAttribute("role", "alert");
            note.setAttribute("data-add-refusal", "");
            form.insertBefore(note, form.firstChild);
        }
        note.textContent = text;
    }

    function wireForm(form) {
        var base = parseInt(form.getAttribute("data-base-price-yen") || "0", 10) || 0;
        var qtyInput = form.querySelector(".qty-input");
        var submit = form.querySelector(".add-to-cart-button");
        var label = submit ? submit.textContent.trim() : "";
        function reprice() {
            if (!submit) {
                return;
            }
            var deltas = 0;
            form.querySelectorAll("input[data-delta-yen]:checked").forEach(function (input) {
                deltas += parseInt(input.getAttribute("data-delta-yen") || "0", 10) || 0;
            });
            var qty = qtyInput ? parseInt(qtyInput.value, 10) || 1 : 1;
            var total = (base + deltas) * qty;
            submit.textContent = total > 0
                ? label + " · ￥" + total.toLocaleString("ja-JP")
                : label;
        }
        form.addEventListener("change", reprice);
        if (qtyInput) {
            qtyInput.addEventListener("input", reprice);
        }
        form.querySelectorAll(".qty-step-btn").forEach(function (button) {
            button.addEventListener("click", function () {
                if (!qtyInput) {
                    return;
                }
                var step = parseInt(button.getAttribute("data-step") || "0", 10) || 0;
                var next = (parseInt(qtyInput.value, 10) || 1) + step;
                qtyInput.value = String(Math.min(20, Math.max(1, next)));
                reprice();
            });
        });
        reprice();
        form.addEventListener("submit", function (event) {
            event.preventDefault();
            if (submit) {
                submit.disabled = true;
            }
            fetch(form.action, {
                method: "POST",
                // Urlencoded, exactly like the native submit: the form layer does not read multipart.
                body: new URLSearchParams(new FormData(form)),
                headers: { "HX-Request": "true" },
                credentials: "same-origin"
            }).then(function (response) {
                // W4-49: once the visit has ended (or the phone
                // must scan again) the answer is empty and names
                // the page to show. The button stays disabled.
                var next = response.headers.get("HX-Redirect");
                if (next) {
                    window.location.assign(next);
                    return undefined;
                }
                // GBUG-4: the server marks a refused add with
                // this header; the body still carries the
                // (unchanged) badge and bar, so their presence
                // alone never means success.
                var refused = /\bcart-refused\b/.test(response.headers.get("HX-Trigger") || "");
                return response.text().then(function (html) {
                    var doc = new DOMParser().parseFromString(html, "text/html");
                    swapFragment(doc, "toast-region");
                    if (refused) {
                        var toastText = doc.querySelector("#toast-region .toast-text");
                        showAddRefusal(form, toastText ? toastText.textContent : "");
                        if (submit) {
                            submit.disabled = false;
                        }
                        return;
                    }
                    // Either fragment in the answer — the cart
                    // bar or the badge — means the add went
                    // through; swap whichever came back.
                    var added = false;
                    if (doc.getElementById("cart-bar")) {
                        swapFragment(doc, "cart-bar");
                        added = true;
                    }
                    if (doc.getElementById("cart-count")) {
                        swapFragment(doc, "cart-count");
                        added = true;
                    }
                    if (added) {
                        closeModal();
                    } else {
                        // W4-50: an error page or an empty answer.
                        showAddRefusal(form, failedText);
                        if (submit) {
                            submit.disabled = false;
                        }
                    }
                });
            }).catch(function () {
                // GBUG-1: never fall back to a native submit.
                // The add may or may not have reached the
                // server, and a second send could add it twice
                // or land on a browser error page. The modal
                // stays open, and the connection bar takes
                // over as for any failed write: "Checking…",
                // further writes blocked, then a GET reload
                // shows the cart as the server has it.
                if (submit) {
                    submit.disabled = false;
                }
                document.dispatchEvent(new CustomEvent("htmx:sendError", {
                    detail: { elt: form, requestConfig: { verb: "post", path: form.action } }
                }));
            });
        });
    }

    function fillModal(doc) {
        modalBody.innerHTML = "";
        // The allergens and the "ask staff" note come along
        // (C06-A6): a guest can add from here without ever
        // seeing the full page.
        var content = document.createElement("div");
        content.className = "item-modal-content";
        var figure = doc.querySelector("figure.item-image");
        if (figure) {
            modalBody.appendChild(document.importNode(figure, true));
        }
        ["h1", ".detail-price", ".tax-lines", ".item-chips", ".frozen-banner", ".item-desc", ".item-description", ".item-tags", ".form-error", ".sold-out-badge", ".sold-out"].forEach(function (selector) {
            var node = doc.querySelector(selector);
            if (node) {
                content.appendChild(document.importNode(node, true));
            }
        });
        var form = doc.querySelector("form.customer-form");
        if (form) {
            var imported = document.importNode(form, true);
            content.appendChild(imported);
            wireForm(imported);
        }
        modalBody.appendChild(content);
    }

    document.addEventListener("click", function (event) {
        var link = event.target.closest ? event.target.closest(".product-card .card-photo, .product-card h3 a") : null;
        if (!link) {
            return;
        }
        event.preventDefault();
        lastTrigger = link;
        modalBody.innerHTML = "<div class=\"item-modal-loading\" aria-hidden=\"true\"></div>";
        openModal();
        fetch(link.href, { credentials: "same-origin" })
            .then(function (response) { return response.text(); })
            .then(function (html) {
                var doc = new DOMParser().parseFromString(html, "text/html");
                // Not a dish page (the phone lost its table, or
                // the dish is gone): show that page in full.
                if (!doc.querySelector("figure.item-image")) {
                    window.location.assign(link.href);
                    return;
                }
                fillModal(doc);
            })
            .catch(function () {
                window.location = link.href;
            });
    });

    if (closeBtn) {
        closeBtn.addEventListener("click", function () { closeModal(); });
    }
    backdrop.addEventListener("click", function (event) {
        if (event.target === backdrop) {
            closeModal();
        }
    });
    document.addEventListener("keydown", function (event) {
        if (event.key === "Escape" && !backdrop.hidden) {
            closeModal();
        }
    });
})();
