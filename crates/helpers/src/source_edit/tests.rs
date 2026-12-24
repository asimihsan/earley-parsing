// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::*;
use bolero::generator::gen_arbitrary;
use proptest::prelude::*;
use proptest::test_runner::TestRunner;

struct MoveCase {
    prefix: &'static str,
    payload: &'static str,
    suffix: &'static str,
    forward: bool,
}

impl MoveCase {
    fn from_raw(raw: [u8; 4]) -> Self {
        let words = ["a;", "é;", "東京;", "🐑;", "a;"];
        Self {
            prefix: words[usize::from(raw[0]) % words.len()],
            payload: words[usize::from(raw[1]) % words.len()],
            suffix: words[usize::from(raw[2]) % words.len()],
            forward: raw[3] & 1 == 0,
        }
    }

    /// Retained origins form a bijection even when equal text occurs elsewhere;
    /// moving in either direction uses original coordinates and keeps UTF-8.
    fn relocation_law(&self) {
        let text = format!("{}{}{}", self.prefix, self.payload, self.suffix);
        let source = SourceText::new(text);
        let start = self.prefix.len();
        let end = start + self.payload.len();
        let payload = source.slice(start..end).expect("payload boundaries");
        let destination = if self.forward { source.text().len() } else { 0 };
        let insertion = Edit::replace(
            source.slice(destination..destination).expect("boundary"),
            vec![Fragment::Retain(payload)],
        );
        let deletion = Edit::replace(payload, vec![]);
        let edits = if self.forward {
            vec![deletion, insertion]
        } else {
            vec![insertion, deletion]
        };
        let plan = EditPlan::compose(&source, edits).expect("one move composes");
        let expected = if self.forward {
            format!("{}{}{}", self.prefix, self.suffix, self.payload)
        } else {
            format!("{}{}{}", self.payload, self.prefix, self.suffix)
        };
        assert_eq!(plan.candidate(), expected);
        let all = source.slice(0..source.text().len()).expect("whole source");
        let pieces = plan.mapping().range(all).expect("owned source");
        assert_eq!(
            pieces
                .iter()
                .map(|piece| piece.original().len())
                .sum::<usize>(),
            source.text().len()
        );
        for piece in pieces {
            let (MappingKind::Preserved { candidate } | MappingKind::Relocated { candidate }) =
                piece.kind()
            else {
                panic!("a pure move loses no original bytes");
            };
            assert_eq!(
                &source.text()[piece.original().as_range()],
                &plan.candidate()[candidate.as_range()]
            );
        }
        let [moved]: [MappedPiece; 1] = plan
            .mapping()
            .range(payload)
            .expect("owned payload")
            .try_into()
            .expect("one piece");
        let MappingKind::Relocated { candidate } = moved.kind() else {
            panic!("move provenance retained");
        };
        for offset in 0..=payload.text().len() {
            if payload.text().is_char_boundary(offset) {
                let boundary = source
                    .slice(start + offset..start + offset)
                    .expect("character boundary");
                let affinity = if offset == payload.text().len() {
                    Affinity::Before
                } else {
                    Affinity::After
                };
                assert_eq!(
                    plan.mapping()
                        .boundary(boundary, affinity)
                        .expect("moved point"),
                    candidate.start() + offset
                );
            }
        }
    }
}

struct BatchCase {
    parts: [&'static str; 5],
}

impl BatchCase {
    fn from_raw(raw: [u8; 5]) -> Self {
        let words = ["aα;", "東京;", "🐑x;", "aα;", "éz;"];
        Self {
            parts: raw.map(|value| words[usize::from(value) % words.len()]),
        }
    }

    /// Several original-coordinate edits partition every original byte exactly
    /// once, even when a suffix moves into an interior replacement and other
    /// replacements mix newly authored and partially retained bytes.
    fn composition_law(&self) {
        let [prefix, moving, first_replaced, second_replaced, suffix] = self.parts;
        let source =
            SourceText::new([prefix, moving, first_replaced, second_replaced, suffix].concat());
        let b_start = prefix.len();
        let c_start = b_start + moving.len();
        let d_start = c_start + first_replaced.len();
        let e_start = d_start + second_replaced.len();
        let first_char_end = |part: &str| part.char_indices().nth(1).expect("two characters").0;
        let b_cut = b_start + first_char_end(moving);
        let c_cut = c_start + first_char_end(first_replaced);
        let d_cut = d_start + first_char_end(second_replaced);
        let slice = |start, end| source.slice(start..end).expect("segment boundaries");
        let edits = vec![
            Edit::replace(
                slice(b_start, c_start),
                vec![
                    Fragment::Retain(slice(b_start, b_cut)),
                    Fragment::Insert("!".into()),
                ],
            ),
            Edit::replace(
                slice(c_start, d_start),
                vec![
                    Fragment::Insert("<".into()),
                    Fragment::Retain(slice(c_start, c_cut)),
                ],
            ),
            Edit::replace(
                slice(d_start, e_start),
                vec![
                    Fragment::Retain(slice(b_cut, c_start)),
                    Fragment::Insert("ζ".into()),
                    Fragment::Retain(slice(d_start, d_cut)),
                ],
            ),
        ];
        let plan = EditPlan::compose(&source, edits).expect("disjoint batch");
        let expected = format!(
            "{prefix}{}!<{}{}ζ{}{suffix}",
            &moving[..first_char_end(moving)],
            &first_replaced[..first_char_end(first_replaced)],
            &moving[first_char_end(moving)..],
            &second_replaced[..first_char_end(second_replaced)]
        );
        assert_eq!(plan.candidate(), expected);

        assert_complete_original_partition(&plan, &source);

        self.correspondence_law(&source, &plan, &expected);
        Self::detached_transaction_law(&source, plan, &expected);
    }

    /// Detaching the validated plan preserves its exact candidate and source
    /// correspondence after the original snapshot and parse are gone.
    fn detached_transaction_law(source: &SourceText, plan: EditPlan<'_>, expected: &str) {
        let original = source.text().to_owned();
        let whole = source.slice(0..original.len()).expect("whole source");
        let mapped_before = plan.mapping().range(whole).expect("live mapping");
        let inserted_before = plan.mapping().inserted().to_vec();
        let detached = plan.into_owned();
        assert_eq!(detached.original_source(), original);
        assert_eq!(detached.candidate(), expected);
        let mut rebuilt = String::new();
        let mut cursor = 0;
        for edit in detached.edits() {
            assert!(cursor <= edit.target().start());
            rebuilt.push_str(&original[cursor..edit.target().start()]);
            rebuilt.push_str(edit.replacement());
            cursor = edit.target().end();
        }
        rebuilt.push_str(&original[cursor..]);
        assert_eq!(rebuilt, detached.candidate());

        let owned_whole = detached
            .source_slice(0..original.len())
            .expect("detached source");
        assert_eq!(
            detached
                .mapping()
                .range(owned_whole)
                .expect("owned mapping"),
            mapped_before
        );
        assert_eq!(detached.mapping().inserted(), inserted_before);
        let foreign = SourceText::new(original);
        assert!(matches!(
            detached
                .mapping()
                .range(foreign.slice(0..foreign.text().len()).expect("same bytes")),
            Err(EditError::ForeignSource { .. })
        ));
    }

    fn correspondence_law(&self, source: &SourceText, plan: &EditPlan<'_>, expected: &str) {
        let [prefix, moving, first_replaced, second_replaced, suffix] = self.parts;
        let b_start = prefix.len();
        let c_start = b_start + moving.len();
        let d_start = c_start + first_replaced.len();
        let e_start = d_start + second_replaced.len();
        let first_char_end = |part: &str| part.char_indices().nth(1).expect("two characters").0;
        let b_cut = b_start + first_char_end(moving);
        let c_cut = c_start + first_char_end(first_replaced);
        let d_cut = d_start + first_char_end(second_replaced);
        let slice = |start, end| source.slice(start..end).expect("segment boundaries");
        let a_len = prefix.len();
        let b_first_len = first_char_end(moving);
        let c_first_len = first_char_end(first_replaced);
        let b_rest_len = moving.len() - b_first_len;
        let d_first_len = first_char_end(second_replaced);
        let expected_retained = [
            (slice(0, b_start), Span::new(0, a_len)),
            (slice(b_start, b_cut), Span::new(a_len, a_len + b_first_len)),
            (
                slice(b_cut, c_start),
                Span::new(
                    a_len + b_first_len + 1 + 1 + c_first_len,
                    a_len + b_first_len + 1 + 1 + c_first_len + b_rest_len,
                ),
            ),
            (
                slice(c_start, c_cut),
                Span::new(
                    a_len + b_first_len + 1 + 1,
                    a_len + b_first_len + 1 + 1 + c_first_len,
                ),
            ),
            (
                slice(d_start, d_cut),
                Span::new(
                    a_len + b_first_len + 1 + 1 + c_first_len + b_rest_len + "ζ".len(),
                    a_len
                        + b_first_len
                        + 1
                        + 1
                        + c_first_len
                        + b_rest_len
                        + "ζ".len()
                        + d_first_len,
                ),
            ),
            (
                slice(e_start, source.text().len()),
                Span::new(expected.len() - suffix.len(), expected.len()),
            ),
        ];
        for (original, destination) in expected_retained {
            let [piece]: [MappedPiece; 1] = plan
                .mapping()
                .range(original)
                .expect("origin")
                .try_into()
                .expect("one retained piece");
            let actual = match piece.kind() {
                MappingKind::Preserved { candidate } | MappingKind::Relocated { candidate } => {
                    candidate
                }
                other => panic!("retained source was changed: {other:?}"),
            };
            assert_eq!(actual, destination);
        }
        self.changed_correspondence_law(source, plan);
    }

    fn changed_correspondence_law(&self, source: &SourceText, plan: &EditPlan<'_>) {
        let [prefix, moving, first_replaced, second_replaced, _suffix] = self.parts;
        let first_char_end = |part: &str| part.char_indices().nth(1).expect("two characters").0;
        let b_start = prefix.len();
        let c_start = b_start + moving.len();
        let d_start = c_start + first_replaced.len();
        let e_start = d_start + second_replaced.len();
        let c_cut = c_start + first_char_end(first_replaced);
        let d_cut = d_start + first_char_end(second_replaced);
        let a_len = prefix.len();
        let b_first_len = first_char_end(moving);
        let c_first_len = first_char_end(first_replaced);
        let b_rest_len = moving.len() - b_first_len;
        let d_first_len = first_char_end(second_replaced);
        let slice = |start, end| source.slice(start..end).expect("segment boundaries");
        let bang_start = a_len + b_first_len;
        let less_start = bang_start + 1;
        let first_value_start = less_start + 1;
        let moved_rest_start = first_value_start + c_first_len;
        let zeta_start = moved_rest_start + b_rest_len;
        let second_value_start = zeta_start + "ζ".len();
        let second_value_end = second_value_start + d_first_len;
        assert_eq!(
            plan.mapping().inserted(),
            &[
                Span::new(bang_start, less_start),
                Span::new(less_start, first_value_start),
                Span::new(zeta_start, second_value_start),
            ]
        );
        for (removed, destination) in [
            (
                slice(c_cut, d_start),
                Span::new(less_start, moved_rest_start),
            ),
            (
                slice(d_cut, e_start),
                Span::new(moved_rest_start, second_value_end),
            ),
        ] {
            let [piece]: [MappedPiece; 1] = plan
                .mapping()
                .range(removed)
                .expect("removed origin")
                .try_into()
                .expect("one changed piece");
            assert_eq!(piece.original(), removed.span());
            assert_eq!(
                piece.kind(),
                MappingKind::Replaced {
                    candidate: destination
                }
            );
        }
        assert_complete_candidate_partition(plan, source);
    }
}

fn assert_complete_original_partition(plan: &EditPlan<'_>, source: &SourceText) {
    let whole = source.slice(0..source.text().len()).expect("whole source");
    let pieces = plan.mapping().range(whole).expect("owned source");
    let mut next_original = 0;
    for piece in &pieces {
        assert_eq!(piece.original().start(), next_original);
        next_original = piece.original().end();
        if let MappingKind::Preserved { candidate } | MappingKind::Relocated { candidate } =
            piece.kind()
        {
            assert_eq!(
                &source.text()[piece.original().as_range()],
                &plan.candidate()[candidate.as_range()]
            );
        }
    }
    assert_eq!(next_original, source.text().len());
}

fn assert_complete_candidate_partition(plan: &EditPlan<'_>, source: &SourceText) {
    let whole = source.slice(0..source.text().len()).expect("whole source");
    let mut destinations: Vec<Span> = plan
        .mapping()
        .range(whole)
        .expect("owned source")
        .into_iter()
        .filter_map(|piece| match piece.kind() {
            MappingKind::Preserved { candidate } | MappingKind::Relocated { candidate } => {
                Some(candidate)
            }
            MappingKind::Deleted | MappingKind::Replaced { .. } => None,
        })
        .chain(plan.mapping().inserted().iter().copied())
        .collect();
    destinations.sort_by_key(|span| span.start());
    let mut next_candidate = 0;
    for destination in destinations {
        assert_eq!(destination.start(), next_candidate);
        next_candidate = destination.end();
    }
    assert_eq!(next_candidate, plan.candidate().len());
}

#[test]
fn composition_proptest() {
    TestRunner::default()
        .run(&any::<[u8; 5]>(), |raw| {
            BatchCase::from_raw(raw).composition_law();
            Ok(())
        })
        .expect("composition law");
}

#[test]
fn composition_bolero() {
    bolero::check!()
        .with_iterations(128)
        .with_generator(gen_arbitrary::<[u8; 5]>())
        .for_each(|&raw| BatchCase::from_raw(raw).composition_law());
}

#[test]
fn relocation_proptest() {
    TestRunner::default()
        .run(&any::<[u8; 4]>(), |raw| {
            MoveCase::from_raw(raw).relocation_law();
            Ok(())
        })
        .expect("relocation law");
}

#[test]
fn relocation_bolero() {
    bolero::check!()
        .with_iterations(128)
        .with_generator(gen_arbitrary::<[u8; 4]>())
        .for_each(|&raw| MoveCase::from_raw(raw).relocation_law());
}

#[test]
fn equal_declarations_keep_distinct_origins_in_both_directions() {
    for forward in [true, false] {
        MoveCase {
            prefix: "a;",
            payload: "a;",
            suffix: "a;",
            forward,
        }
        .relocation_law();
    }
}

#[test]
fn jsonc_property_value_replacement_preserves_surrounding_trivia() {
    let source = SourceText::new(
        r#"{
  // keep
  "count": 12 /* note */
}
"#,
    );
    let start = source.text().find("12").expect("fixture token");
    let value = source.slice(start..start + 2).expect("value token");
    let plan = EditPlan::compose(
        &source,
        vec![Edit::replace(value, vec![Fragment::Insert("300".into())])],
    )
    .expect("replacement");
    assert_eq!(
        plan.candidate(),
        r#"{
  // keep
  "count": 300 /* note */
}
"#
    );
    assert!(matches!(
        plan.mapping().range(value).expect("range")[0].kind(),
        MappingKind::Replaced { .. }
    ));
    assert!(matches!(
        plan.mapping().boundary(
            source.slice(start + 1..start + 1).expect("boundary"),
            Affinity::After
        ),
        Err(EditError::ChangedBoundary { .. })
    ));
}

#[test]
fn detached_plan_survives_original_snapshot_lifetime() {
    let detached = {
        let source = SourceText::new("éabc");
        let target = source.slice(2..3).expect("target");
        EditPlan::compose(
            &source,
            vec![Edit::replace(target, vec![Fragment::Insert("🐑".into())])],
        )
        .expect("validated replacement")
        .into_owned()
    };
    assert_eq!(detached.candidate(), "é🐑bc");
    let target = detached.source_slice(2..3).expect("owned target");
    assert!(matches!(
        detached.mapping().range(target).expect("owned mapping")[0].kind(),
        MappingKind::Replaced { .. }
    ));
    assert!(matches!(
        detached.mapping().boundary(
            detached.source_slice(2..2).expect("owned boundary"),
            Affinity::After,
        ),
        Err(EditError::ChangedBoundary { .. })
    ));
}

#[test]
fn invalid_foreign_conflicting_and_duplicate_origins_are_refused() {
    let source = SourceText::new("éabc");
    let other = SourceText::new("éabc");
    assert!(matches!(
        source.slice(1..2),
        Err(EditError::SplitCharacter { .. })
    ));
    assert!(matches!(
        source.slice(std::ops::Range { start: 4, end: 3 }),
        Err(EditError::InvalidRange { .. })
    ));
    assert!(matches!(
        source.slice(0..20),
        Err(EditError::InvalidRange { .. })
    ));
    assert!(matches!(
        EditPlan::compose(
            &source,
            vec![Edit::replace(other.slice(0..2).expect("foreign"), vec![])]
        ),
        Err(EditError::ForeignSource { .. })
    ));
    let at = source.slice(2..2).expect("insertion");
    assert!(matches!(
        EditPlan::compose(
            &source,
            vec![Edit::replace(at, vec![]), Edit::replace(at, vec![])]
        ),
        Err(EditError::ConflictingTargets { .. })
    ));
    let retained = source.slice(2..3).expect("retained");
    assert!(matches!(
        EditPlan::compose(
            &source,
            vec![Edit::replace(at, vec![Fragment::Retain(retained)])]
        ),
        Err(EditError::DuplicateOrigin { .. })
    ));
    assert!(matches!(
        EditPlan::compose(
            &source,
            vec![Edit::replace(
                at,
                vec![Fragment::Retain(other.slice(2..3).expect("foreign"))]
            )]
        ),
        Err(EditError::ForeignSource { .. })
    ));
}

#[test]
fn inserted_boundary_affinity_and_crossing_ranges_remain_explicit() {
    let source = SourceText::new("abc");
    let at = source.slice(1..1).expect("boundary");
    let plan = EditPlan::compose(
        &source,
        vec![Edit::replace(at, vec![Fragment::Insert("XYZ".into())])],
    )
    .expect("insert");
    assert_eq!(
        plan.mapping()
            .boundary(at, Affinity::Before)
            .expect("before"),
        1
    );
    assert_eq!(
        plan.mapping().boundary(at, Affinity::After).expect("after"),
        4
    );
    assert_eq!(
        plan.mapping()
            .range(source.slice(0..3).expect("whole"))
            .expect("pieces")
            .len(),
        2
    );
    assert_eq!(plan.mapping().inserted(), &[Span::new(1, 4)]);
    assert_eq!(
        plan.mapping()
            .boundary(source.slice(0..1).expect("selection"), Affinity::After),
        Err(EditError::NonemptyBoundary {
            span: Span::new(0, 1)
        })
    );
}
