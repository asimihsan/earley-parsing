// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Archived lexers retained for parity tests and reference.

pub mod v0;
pub mod v1;
pub mod v2;
pub mod v3;
pub mod v4;
pub mod v5;
pub mod v6;

pub use v0::{LexV0Error, lex_v0_non_string};
pub use v1::{LexV1Error, lex_v1_basic_strings};
pub use v2::{LexV2Error, lex_v2_basic_string_escapes};
pub use v3::{LexV3Error, lex_v3_multiline_strings};
pub use v4::{LexV4Error, lex_v4_raw_strings};
pub use v5::{LexV5Error, lex_v5_string_interpolation};
pub use v6::{LexV6Error, lex_v6_doc_comment_shebang_and_identifiers};
