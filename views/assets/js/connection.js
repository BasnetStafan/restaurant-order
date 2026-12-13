// UX-X6: the connection bar, shared by the staff and guest
// pages. Plain vanilla JavaScript by project rule.
//
// Owner rule (UQ4-7, W4-R7): reads and polls may be retried;
// a write is NEVER sent again by this code. When a write
// (any htmx request that is not a GET) fails to reach the
// server, the page cannot know whether the server acted on
// it, so it says "Checking…", blocks further writes, waits
// until the server answers, then reloads the page with a GET:
// what the server now shows is the answer (done, or not done
// with the button live again). Nothing the guest or the
// cashier built is lost: carts and slips live on the server.
(() => {
    const bar = document.getElementById("conn-bar");
    if (!bar) {
        return;
    }
    // The first retry waits 1.5 s, then the wait doubles up to
    // 15 s; any successful request also clears the bar.
    const FIRST_WAIT_MS = 1500;
    const MAX_WAIT_MS = 15000;
    let state = "ok"; // "ok" | "reconnecting" | "checking"
    let wait = FIRST_WAIT_MS;
    let timer = null;
    const pendingReads = [];

    const setState = (next) => {
        state = next;
        document.documentElement.classList.toggle("is-conn-checking", next === "checking");
        if (next === "ok") {
            bar.hidden = true;
            bar.textContent = "";
            bar.removeAttribute("data-state");
            return;
        }
        const text = next === "checking" ? bar.dataset.textChecking : bar.dataset.textReconnecting;
        bar.dataset.state = next;
        bar.setAttribute("role", next === "checking" ? "alert" : "status");
        bar.textContent = text || "";
        bar.hidden = false;
    };

    const isWrite = (detail) => {
        const verb = ((detail && detail.requestConfig && detail.requestConfig.verb) || "get").toLowerCase();
        return verb !== "get";
    };

    // Ask the server whether it is reachable; a GET that
    // changes nothing.
    const probe = () => {
        timer = null;
        fetch("/healthz", { cache: "no-store", credentials: "same-origin" })
            .then((response) => {
                if (!response.ok) {
                    throw new Error("not ok");
                }
                recovered();
            })
            .catch(() => {
                wait = Math.min(wait * 2, MAX_WAIT_MS);
                schedule();
            });
    };
    const schedule = () => {
        if (!timer) {
            timer = window.setTimeout(probe, wait);
        }
    };

    const recovered = () => {
        if (timer) {
            window.clearTimeout(timer);
            timer = null;
        }
        wait = FIRST_WAIT_MS;
        if (state === "checking") {
            // The verification: the page as the server has it
            // now. replace() keeps the history clean and is a
            // GET, never a re-post.
            window.location.replace(window.location.href);
            return;
        }
        setState("ok");
        // Retry the reads that failed (never a write).
        const reads = pendingReads.splice(0);
        reads.forEach((read) => {
            if (window.htmx && document.contains(read.elt)) {
                window.htmx.ajax("GET", read.path, { source: read.elt, target: read.target, swap: read.swap });
            }
        });
    };

    const lost = (event) => {
        const detail = event.detail || {};
        if (isWrite(detail)) {
            setState("checking");
        } else {
            if (state !== "checking") {
                setState("reconnecting");
            }
            const elt = detail.elt;
            const polled = elt && elt.getAttribute && (elt.hasAttribute("data-poll") || /\bevery\b/.test(elt.getAttribute("hx-trigger") || ""));
            const config = detail.requestConfig;
            // A poll retries on its own clock; a one-off read
            // is queued for the moment the server answers.
            if (!polled && elt && config && config.path) {
                const target = config.target || elt;
                const swap = (elt.getAttribute && elt.getAttribute("hx-swap")) || "innerHTML";
                if (!pendingReads.some((r) => r.elt === elt && r.path === config.path)) {
                    pendingReads.push({ elt, path: config.path, target, swap });
                }
            }
        }
        schedule();
    };

    document.addEventListener("htmx:sendError", lost);
    document.addEventListener("htmx:timeout", lost);
    document.addEventListener("htmx:afterRequest", (event) => {
        const xhr = event.detail && event.detail.xhr;
        if (state !== "ok" && xhr && xhr.status > 0) {
            recovered();
        }
    });
    // While a write is being checked, no other write may leave:
    // pressing again must not act twice.
    document.addEventListener("htmx:beforeRequest", (event) => {
        if (state === "checking" && isWrite(event.detail)) {
            event.preventDefault();
        }
    });
    document.addEventListener("submit", (event) => {
        if (state === "checking") {
            event.preventDefault();
            event.stopPropagation();
        }
    }, true);
    window.addEventListener("offline", () => {
        if (state === "ok") {
            setState("reconnecting");
        }
        schedule();
    });
    window.addEventListener("online", () => {
        if (state !== "ok") {
            window.clearTimeout(timer);
            timer = null;
            probe();
        }
    });
    // The other scripts defer their own "connection failed"
    // toast to this bar.
    window.timuruConnection = { state: () => state };
})();
