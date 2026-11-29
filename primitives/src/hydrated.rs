//! Whether the page has finished hydrating: the one fact that decides if a client render has
//! server markup to match (backlog row 543).
//!
//! A component created after hydration (a lightbox opened by a click, a route navigated to on the
//! client) has no server markup, so it may render its narrowest first frame. A component rendered
//! during hydration must match the server's markup. The flag flips in an effect, and effects run
//! after the whole hydrating render, so a component reading it during render sees `false` for the
//! entire hydration pass.

use dioxus::prelude::*;

static HYDRATED: GlobalSignal<bool> = Global::new(|| false);

/// Whether hydration has finished. Read during render (untracked).
pub(crate) fn is_hydrated() -> bool {
    *HYDRATED.peek()
}

/// Records that hydration has finished. Call from an effect.
pub(crate) fn mark_hydrated() {
    if !*HYDRATED.peek() {
        *HYDRATED.write() = true;
    }
}
