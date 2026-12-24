// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Shared support for integration tests.

/// Initialise a *very* simple `tracing` subscriber for integration tests.
///
/// Calling this multiple times is cheap: the underlying `Once` ensures
/// initialisation happens only once per test process. The subscriber is kept
/// here, rather than in `earley-parsing-core`, so normal library users do not
/// inherit test diagnostics dependencies.
#[allow(clippy::missing_panics_doc)]
pub fn init_tracing() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if std::env::var_os("RUST_LOG").is_none() {
        return;
    }
    ONCE.call_once(|| {
        let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("trace"));
        let _ = tracing_subscriber::fmt()
            .without_time()
            .with_env_filter(env_filter)
            .with_test_writer()
            .try_init();
    });
}
