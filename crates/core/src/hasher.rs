// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Hasher type aliases.
//!
//! Default: `rustc_hash::FxHashMap/Set` for speed and WASM-friendliness.
//! Opt out with the crate feature `std-hash` to fall back to the
//! standard library's SipHash-based maps (higher quality, slower).
//!
//! Example:
//! ```toml
//! earley-parsing-core = { version = "0.1", default-features = false, features = ["std-hash"] }
//! ```
//!

#[cfg(feature = "std-hash")]
mod imp {
    /// Default: `std::collections::HashMap/Set` for speed and WASM-friendliness.
    /// Opt out with the crate feature `std-hash` to fall back to the
    /// standard library's SipHash-based maps (higher quality, slower).
    pub type HashMap<K, V> = std::collections::HashMap<K, V>;

    /// Default: `std::collections::HashSet` for speed and WASM-friendliness.
    /// Opt out with the crate feature `std-hash` to fall back to the
    /// standard library's SipHash-based maps (higher quality, slower).
    pub type HashSet<T> = std::collections::HashSet<T>;
}

#[cfg(not(feature = "std-hash"))]
mod imp {
    /// Default: `rustc_hash::FxHashMap` for speed and WASM-friendliness.
    /// Opt out with the crate feature `std-hash` to fall back to the
    /// standard library's SipHash-based maps (higher quality, slower).
    pub type HashMap<K, V> = rustc_hash::FxHashMap<K, V>;

    /// Default: `rustc_hash::FxHashSet` for speed and WASM-friendliness.
    pub type HashSet<T> = rustc_hash::FxHashSet<T>;
}

pub use imp::{HashMap, HashSet};
