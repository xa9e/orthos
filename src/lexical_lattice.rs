//! One column of the lexical lattice, rebuilt at each source occurrence.
//!
//! All edges consume the same nonempty UTF-8 span. A path takes either
//! KEEP or one alternative, never two overlapping edits. The detector
//! streams disjoint token spans, so no cartesian product of paths or
//! modified document is needed. Only the *input alternatives* are cacheable.

use crate::Span;

const MAX_ALTERNATIVES: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Origin {
    Keep,
    KeyboardNeighbor,
}

#[derive(Clone, Copy)]
struct Edge<'a> {
    surface: &'a str,
    origin: Origin,
}

pub(crate) struct LexicalLattice<'a> {
    span: Span,
    edges: [Option<Edge<'a>>; MAX_ALTERNATIVES + 1],
}

/// Evidence from a confirmed local relation, not an edit score.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Support {
    Supported,
    /// A complete check rejected every reading. Missing data is Unknown.
    Incompatible,
    Unknown,
}

/// Review only. Even a singleton is not a verified edit, and neither
/// entry in a pair is preferred. Ignoring any suggestion is always legal.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Decision<'a> {
    Keep,
    Single(&'a str),
    Pair([&'a str; 2]),
}

impl<'a> LexicalLattice<'a> {
    /// Stage a complete, already lexically licensed set. Reject malformed
    /// or truncated input as a whole, never classify a promising prefix.
    pub(crate) fn new(
        text: &'a str,
        span: Span,
        alternatives: impl IntoIterator<Item = &'a str>,
        origin: Origin,
        truncated: bool,
    ) -> Option<Self> {
        if truncated || origin == Origin::Keep {
            return None;
        }
        let mut lattice = Self {
            span,
            edges: [None; MAX_ALTERNATIVES + 1],
        };
        let observed = text.get(lattice.span.start..lattice.span.end)?;
        if observed.is_empty() {
            return None;
        }
        lattice.edges[0] = Some(Edge {
            surface: observed,
            origin: Origin::Keep,
        });
        for (i, surface) in alternatives.into_iter().enumerate() {
            if i >= MAX_ALTERNATIVES
                || surface.is_empty()
                || lattice.edges[..=i]
                    .iter()
                    .flatten()
                    .any(|e| e.surface == surface)
            {
                return None;
            }
            lattice.edges[i + 1] = Some(Edge { surface, origin });
        }
        lattice.edges[1]?;
        Some(lattice)
    }

    /// Prune only disproved paths. Lack of context preserves an existing
    /// lexical singleton or tie; it cannot turn a tie into a winner.
    pub(crate) fn review(&self, mut classify: impl FnMut(&str) -> Support) -> Decision<'a> {
        let mut review = Decision::Keep;
        let mut supported = false;
        let mut rejected = false;
        for edge in self.edges.iter().flatten() {
            if edge.origin == Origin::Keep {
                continue;
            }
            match classify(edge.surface) {
                Support::Supported => supported = true,
                Support::Unknown => (),
                Support::Incompatible => {
                    rejected = true;
                    continue;
                }
            }
            review = match review {
                Decision::Keep => Decision::Single(edge.surface),
                Decision::Single(other) => {
                    let mut pair = [other, edge.surface];
                    pair.sort_unstable(); // stable presentation, not ranking
                    Decision::Pair(pair)
                }
                // Too many plausible paths for the review interface.
                Decision::Pair(_) => return Decision::Keep,
            };
        }
        if rejected && !supported {
            Decision::Keep
        } else {
            review
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Decision::{Keep, Pair, Single};
    use super::Origin::KeyboardNeighbor;
    use super::Support::{Incompatible, Supported, Unknown};
    use super::*;

    const TYPO: &str = "пишкт";
    const FORMS: [&str; 2] = ["пишет", "пишут"];

    fn stage<const N: usize>(forms: [&'static str; N]) -> Option<LexicalLattice<'static>> {
        LexicalLattice::new(
            TYPO,
            Span::new(0, TYPO.len()),
            forms,
            KeyboardNeighbor,
            false,
        )
    }

    #[test]
    fn every_pair_outcome_is_independent_of_enumeration_order() {
        for forms in [FORMS, [FORMS[1], FORMS[0]]] {
            let lattice = stage(forms).unwrap();
            for (a, b, expected) in [
                (Supported, Incompatible, Single(FORMS[0])),
                (Incompatible, Supported, Single(FORMS[1])),
                (Supported, Supported, Pair(FORMS)),
                (Supported, Unknown, Pair(FORMS)),
                (Unknown, Supported, Pair(FORMS)),
                (Unknown, Unknown, Pair(FORMS)),
                (Incompatible, Incompatible, Keep),
                (Incompatible, Unknown, Keep),
                (Unknown, Incompatible, Keep),
            ] {
                let mut seen = Vec::new();
                let result = lattice.review(|word| {
                    seen.push(word.to_owned());
                    if word == FORMS[0] { a } else { b }
                });
                assert_eq!(result, expected);
                assert_eq!(seen, forms); // each once; never run the constraint on KEEP
            }
        }
    }

    #[test]
    fn same_surface_different_spans_do_not_share_a_contextual_decision() {
        let text = "💬 он пишкт, они пишкт";
        let mut occurrences = text.match_indices(TYPO);
        for winner in FORMS {
            let (start, _) = occurrences.next().unwrap();
            let span = Span::new(start, start + TYPO.len());
            let lattice = LexicalLattice::new(text, span, FORMS, KeyboardNeighbor, false).unwrap();
            assert_eq!(lattice.edges[0].unwrap().surface, TYPO);
            assert_eq!(lattice.edges[0].unwrap().origin, Origin::Keep);
            assert_eq!(
                lattice.review(|word| if word == winner {
                    Supported
                } else {
                    Incompatible
                }),
                Single(winner)
            );
        }
    }

    #[test]
    fn no_first_hit_no_top_two_and_no_implicit_context() {
        let one = stage(["пишет"]).unwrap();
        assert_eq!(one.review(|_| Unknown), Single("пишет"));
        assert_eq!(one.review(|_| Incompatible), Keep);
        let four = stage(["пишем", "пишет", "пишут", "пишешь"]).unwrap();
        assert_eq!(four.review(|_| Supported), Keep);
        assert_eq!(
            four.review(|word| if word == "пишешь" {
                Supported
            } else {
                Incompatible
            }),
            Single("пишешь")
        );
        assert_eq!(
            four.review(|word| if FORMS.contains(&word) {
                Supported
            } else {
                Incompatible
            }),
            Pair(FORMS)
        );
    }

    #[test]
    fn invalid_set_or_utf8_span_cannot_be_partially_reviewed() {
        assert!(stage([]).is_none());
        assert!(stage(["пишет", "пишет"]).is_none());
        assert!(stage(["пишет", TYPO]).is_none());
        assert!(stage(["пишет", ""]).is_none());
        for span in [
            Span::new(0, 0),
            Span::new(3, 2),
            Span::new(1, TYPO.len()),
            Span::new(0, 3),
            Span::new(0, usize::MAX),
        ] {
            assert!(LexicalLattice::new(TYPO, span, FORMS, KeyboardNeighbor, false).is_none());
        }
        let span = Span::new(0, TYPO.len());
        assert!(LexicalLattice::new(TYPO, span, FORMS, Origin::Keep, false).is_none());
        let truncated = FORMS
            .into_iter()
            .inspect(|_| panic!("known incomplete set"));
        assert!(LexicalLattice::new(TYPO, span, truncated, KeyboardNeighbor, true).is_none());
        let mut read = 0;
        let many = ["а", "б", "в", "г", "д", "е"]
            .into_iter()
            .inspect(|_| read += 1);
        assert!(LexicalLattice::new(TYPO, span, many, KeyboardNeighbor, false).is_none());
        assert_eq!(read, MAX_ALTERNATIVES + 1);
    }
}
