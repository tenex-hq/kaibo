//! A wikilink from a page in one domain to a page in another must be
//! answered by a wikilink back, because GitHub renders no backlinks and a
//! reader of the target would never learn the other domain leans on it.
//! Links inside code spans and fenced blocks do not count, and a link to a
//! page that does not exist is not this rule's concern. The violation is
//! reported on the page holding the one-way link, once per target page.

use super::{Corpus, CorpusRule, corpus_violation, domain_of, file_stem};
use crate::lint::Violation;
use crate::trust;

pub(crate) struct CrossDomainBacklinksRule;

impl CorpusRule for CrossDomainBacklinksRule {
    fn id(&self) -> &'static str {
        "cross-domain-backlinks"
    }

    fn check(&self, corpus: &Corpus) -> Vec<Violation> {
        let graph = corpus.link_graph();
        let mut out = Vec::new();
        for (from, targets) in graph.iter().enumerate() {
            let source = &corpus.pages[from].repo_relative_path;
            for &to in targets {
                let target = &corpus.pages[to].repo_relative_path;
                if domain_of(source) == domain_of(target) || graph[to].contains(&from) {
                    continue;
                }
                out.push(corpus_violation(
                    self,
                    source,
                    format!(
                        "links to [[{}]] in another domain, but {} does not link back; add [[{}]] there",
                        trust::strip_control_chars(file_stem(target)),
                        trust::strip_control_chars(target),
                        trust::strip_control_chars(file_stem(source)),
                    ),
                ));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lint::rules::corpus_of;

    fn found(pages: &[(&str, &str)]) -> Vec<(String, String)> {
        CrossDomainBacklinksRule
            .check(&corpus_of(pages))
            .into_iter()
            .map(|v| (v.path, v.message))
            .collect()
    }

    #[test]
    fn a_one_way_cross_domain_link_is_reported_on_the_linking_page() {
        let out = found(&[
            ("azure/reference/a.md", "See [[b]]."),
            ("observability/reference/b.md", "No link back."),
        ]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "azure/reference/a.md");
        assert!(out[0].1.contains("[[b]]"));
        assert!(out[0].1.contains("observability/reference/b.md"));
        assert!(out[0].1.contains("[[a]]"));
    }

    #[test]
    fn a_link_answered_by_a_link_back_is_clean() {
        let out = found(&[
            ("azure/reference/a.md", "See [[b]]."),
            ("observability/reference/b.md", "See [[a]]."),
        ]);
        assert!(out.is_empty());
    }

    #[test]
    fn a_link_within_one_domain_needs_no_answer() {
        let out = found(&[
            ("azure/reference/a.md", "See [[b]]."),
            ("azure/how-to/b.md", "Nothing."),
        ]);
        assert!(out.is_empty());
    }

    #[test]
    fn a_link_back_in_a_code_span_or_fence_does_not_answer() {
        let out = found(&[
            ("azure/reference/a.md", "See [[b]]."),
            (
                "observability/reference/b.md",
                "Write `[[a]]`.\n```\n[[a]]\n```",
            ),
        ]);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn a_link_to_a_page_that_does_not_exist_is_ignored() {
        assert!(found(&[("azure/reference/a.md", "See [[nowhere]].")]).is_empty());
    }

    #[test]
    fn two_links_to_the_same_page_report_once() {
        let out = found(&[
            ("azure/reference/a.md", "[[b]] and again [[b|b]]."),
            ("observability/reference/b.md", ""),
        ]);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn each_direction_of_a_pair_missing_its_return_is_reported_separately() {
        let out = found(&[
            ("azure/reference/a.md", "[[b]] [[c]]"),
            ("observability/reference/b.md", ""),
            ("security/reference/c.md", ""),
        ]);
        let paths: Vec<&str> = out.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths, ["azure/reference/a.md", "azure/reference/a.md"]);
    }
}
