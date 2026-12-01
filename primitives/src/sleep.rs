//! The one `sleep` the primitives use: `tokio::time::sleep` on native, `gloo_timers` on wasm.
//!
//! It is `dioxus_sdk_time::sleep`'s own pair of calls without that crate as a dependency. Awaited
//! inside a `spawn`ed task, so the timer is dropped with the owning scope and there is no JS
//! `setTimeout` for anything to forget to clear.
//!
//! On native with no Tokio runtime (a synchronous `VirtualDom` render, as in the SSR unit tests)
//! there is no clock: the sleep never completes, and the task is dropped with its scope.

use std::time::Duration;

/// Waits for `duration`. Never completes on native when no Tokio runtime is running.
pub async fn sleep(duration: Duration) {
    #[cfg(not(target_family = "wasm"))]
    if tokio::runtime::Handle::try_current().is_ok() {
        tokio::time::sleep(duration).await;
    } else {
        std::future::pending::<()>().await;
    }

    #[cfg(target_family = "wasm")]
    gloo_timers::future::sleep(duration).await;
}
