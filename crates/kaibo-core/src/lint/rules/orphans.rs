//! Every page has at least one inbound wikilink from another page, so a
//! reader browsing the corpus without search can reach it. A corpus with a
//! single page is exempt: nothing exists to link to it. A link from a
//! page to itself, from a code span or from a fenced block does not count.

use super::{Corpus, CorpusRule, corpus_violation, file_stem};
use crate::lint::Violation;
use crate::trust;

pub(crate) struct OrphanPagesRule;

impl CorpusRule for OrphanPagesRule {
    fn id(&self) -> &'static str {
        "orphan-pages"
    }

    fn check(&self, corpus: &Corpus) -> Vec<Violation> {
        if corpus.pages.len() < 2 {
            return Vec::new();
        }
        let mut linked = vec![false; corpus.pages.len()];
        for target in corpus.link_graph().into_iter().flatten() {
            linked[target] = true;
        }
        corpus
            .pages
            .iter()
            .zip(linked)
            .filter(|(_, linked)| !linked)
            .map(|(page, _)| {
                corpus_violation(
                    self,
                    &page.repo_relative_path,
                    format!(
                        "no other page links to it; add [[{}]] from a related page",
                        trust::strip_control_chars(file_stem(&page.repo_relative_path)),
                    ),
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lint::rules::corpus_of;

    fn orphans(pages: &[(&str, &str)]) -> Vec<String> {
        OrphanPagesRule
            .check(&corpus_of(pages))
            .into_iter()
            .map(|v| v.path)
            .collect()
    }

    #[test]
    fn a_page_nothing_links_to_is_reported_with_the_link_that_would_fix_it() {
        let out = OrphanPagesRule.check(&corpus_of(&[
            ("azure/reference/a.md", "See [[b]]."),
            ("azure/reference/b.md", ""),
            ("azure/reference/lonely.md", ""),
        ]));
        assert_eq!(out.len(), 2);
        let lonely = out.iter().find(|v| v.path.ends_with("lonely.md")).unwrap();
        assert!(lonely.message.contains("[[lonely]]"));
    }

    #[test]
    fn pages_linked_in_a_chain_leave_only_the_head_an_orphan() {
        let out = orphans(&[
            ("d/reference/a.md", "[[b]]"),
            ("d/reference/b.md", "[[c]]"),
            ("d/reference/c.md", ""),
        ]);
        assert_eq!(out, ["d/reference/a.md"]);
    }

    #[test]
    fn a_self_link_does_not_count() {
        let out = orphans(&[("d/reference/a.md", "[[a]]"), ("d/reference/b.md", "[[a]]")]);
        assert_eq!(out, ["d/reference/b.md"]);
    }

    #[test]
    fn a_link_in_a_code_span_or_fence_does_not_count() {
        let out = orphans(&[
            ("d/reference/a.md", "`[[b]]`\n```\n[[b]]\n```"),
            ("d/reference/b.md", "[[a]]"),
        ]);
        assert_eq!(out, ["d/reference/b.md"]);
    }

    #[test]
    fn a_single_page_corpus_is_exempt() {
        assert!(orphans(&[("d/reference/a.md", "")]).is_empty());
    }

    #[test]
    fn an_empty_corpus_has_no_orphans() {
        assert!(orphans(&[]).is_empty());
    }

    #[test]
    fn a_link_by_alias_or_anchor_counts() {
        let out = orphans(&[
            ("d/reference/a.md", "[[b|the b page]]"),
            ("d/reference/b.md", "[[a#top]]"),
        ]);
        assert!(out.is_empty());
    }
}
