// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use crate::hasher::{HashMap, HashSet};
use crate::local_lexing::TerminalId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Token {
    pub(super) terminal: TerminalId,
    pub(super) end_raw: usize,
}

#[derive(Debug, Default)]
pub(super) struct TokenSet {
    set: HashSet<Token>,
    by_terminal: HashMap<TerminalId, Vec<Token>>,
}

impl TokenSet {
    pub(super) fn admit(&mut self, tok: Token) -> bool {
        if self.set.insert(tok) {
            self.by_terminal.entry(tok.terminal).or_default().push(tok);
            true
        } else {
            false
        }
    }

    pub(super) fn len(&self) -> usize {
        self.set.len()
    }

    pub(super) fn tokens_for_terminal(&self, terminal: TerminalId) -> &[Token] {
        self.by_terminal
            .get(&terminal)
            .map_or(&[], |tokens| tokens.as_slice())
    }
}
