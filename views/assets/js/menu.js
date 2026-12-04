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

  // Live search: filter the cards by name, hide sections
  // with nothing left, show the no-results note when the
  // whole menu misses.
  var search = document.querySelector("[data-menu-search]");
  if (search) {
    var cards = Array.prototype.slice.call(
      document.querySelectorAll("[data-menu-card]")
    );
    var sections = Array.prototype.slice.call(
      document.querySelectorAll("[data-menu-section]")
    );
    var emptyNote = document.querySelector("[data-search-empty]");
    search.addEventListener("input", function () {
      var q = search.value.trim().toLowerCase();
      var visible = 0;
      cards.forEach(function (card) {
        var hit =
          !q ||
          (card.getAttribute("data-name") || "").toLowerCase().indexOf(q) !== -1;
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
        emptyNote.hidden = visible !== 0;
      }
    });
  }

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
          }
        });
      },
      { rootMargin: "-30% 0px -60% 0px" }
    );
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
