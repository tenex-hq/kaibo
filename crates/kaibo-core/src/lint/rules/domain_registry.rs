//! The domain folders on disk, the `## <domain>` sections of `_index.md` and
//! the `CODEOWNERS` lines agree. A domain folder is a top-level folder with a
//! typed subfolder (one the collection mask indexes). Each needs a section
//! and an owner line, and each section needs a folder. A missing or
//! unreadable `_index.md` or `CODEOWNERS` counts as having no entries.

use super::{Corpus, CorpusRule, corpus_violation};
use crate::lint::Violation;
use crate::trust;

pub(crate) struct DomainRegistryRule;

impl CorpusRule for DomainRegistryRule {
    fn id(&self) -> &'static str {
        "domain-registry"
    }

    fn check(&self, corpus: &Corpus) -> Vec<Violation> {
        let sections = corpus.moc_sections.as_deref().unwrap_or(&[]);
        let owned: Vec<&str> = corpus
            .codeowners
            .as_deref()
            .map(owned_folders)
            .unwrap_or_default();
        let mut out = Vec::new();

        for folder in &corpus.domain_folders {
            if !sections.contains(folder) {
                out.push(corpus_violation(
                    self,
                    "_index.md",
                    format!(
                        "domain folder {folder:?} has no `## {folder}` section",
                        folder = trust::strip_control_chars(folder)
                    ),
                ));
            }
        }
        for section in sections {
            if !corpus.domain_folders.contains(section) {
                out.push(corpus_violation(
                    self,
                    "_index.md",
                    format!(
                        "section `## {}` has no domain folder",
                        trust::strip_control_chars(section)
                    ),
                ));
            }
        }
        for folder in &corpus.domain_folders {
            if !owned.contains(&folder.as_str()) {
                out.push(corpus_violation(
                    self,
                    "CODEOWNERS",
                    format!(
                        "domain folder {folder:?} has no `/{folder}/ @owner` line",
                        folder = trust::strip_control_chars(folder)
                    ),
                ));
            }
        }
        out
    }
}

/// The top-level folders a `CODEOWNERS` file gives at least one owner: lines
/// whose pattern is exactly one folder, with or without surrounding slashes.
fn owned_folders(codeowners: &str) -> Vec<&str> {
    codeowners
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pattern = fields.next()?;
            fields.next()?;
            let folder = pattern.trim_matches('/');
            (!folder.is_empty() && !folder.contains(['/', '*'])).then_some(folder)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lint::rules::corpus_of;

    fn corpus(folders: &[&str], sections: Option<&[&str]>, codeowners: Option<&str>) -> Corpus {
        let mut corpus = corpus_of(&[]);
        corpus.domain_folders = folders.iter().map(|s| s.to_string()).collect();
        corpus.moc_sections = sections.map(|s| s.iter().map(|n| n.to_string()).collect());
        corpus.codeowners = codeowners.map(str::to_string);
        corpus
    }

    fn found(corpus: &Corpus) -> Vec<(String, String)> {
        DomainRegistryRule
            .check(corpus)
            .into_iter()
            .map(|v| (v.path, v.message))
            .collect()
    }

    const OWNERS: &str = "# owners\n/azure/ @a\n/security/ @b\n";

    #[test]
    fn folders_sections_and_owner_lines_that_agree_are_clean() {
        let c = corpus(
            &["azure", "security"],
            Some(&["azure", "security"]),
            Some(OWNERS),
        );
        assert!(found(&c).is_empty());
    }

    #[test]
    fn a_folder_without_a_section_is_reported_on_the_index() {
        let c = corpus(&["azure", "security"], Some(&["azure"]), Some(OWNERS));
        let out = found(&c);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "_index.md");
        assert!(out[0].1.contains("## security"));
    }

    #[test]
    fn a_section_without_a_folder_is_reported_on_the_index() {
        let c = corpus(&["azure"], Some(&["azure", "ghost"]), Some("/azure/ @a\n"));
        let out = found(&c);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "_index.md");
        assert!(out[0].1.contains("## ghost"));
    }

    #[test]
    fn a_folder_without_an_owner_line_is_reported_on_codeowners() {
        let c = corpus(
            &["azure", "security"],
            Some(&["azure", "security"]),
            Some("/azure/ @a\n"),
        );
        let out = found(&c);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "CODEOWNERS");
        assert!(out[0].1.contains("/security/"));
    }

    #[test]
    fn an_owner_line_without_a_handle_does_not_count() {
        let c = corpus(&["azure"], Some(&["azure"]), Some("/azure/\n"));
        assert_eq!(found(&c).len(), 1);
    }

    #[test]
    fn a_comment_or_a_nested_path_is_not_an_owner_line() {
        let c = corpus(
            &["azure"],
            Some(&["azure"]),
            Some("# /azure/ @a\n/azure/reference/ @a\n"),
        );
        assert_eq!(found(&c).len(), 1);
    }

    #[test]
    fn owner_lines_written_without_the_leading_or_trailing_slash_count() {
        let c = corpus(
            &["azure", "security"],
            Some(&["azure", "security"]),
            Some("azure/ @a\n/security @b\n"),
        );
        assert!(found(&c).is_empty());
    }

    #[test]
    fn a_missing_index_and_codeowners_report_every_folder_in_both() {
        let c = corpus(&["azure"], None, None);
        let paths: Vec<String> = found(&c).into_iter().map(|(p, _)| p).collect();
        assert_eq!(paths, ["_index.md", "CODEOWNERS"]);
    }

    #[test]
    fn a_control_character_in_a_section_name_cannot_forge_a_line_of_output() {
        let c = corpus(
            &["azure"],
            Some(&["azure", "ghost\rinjected: line"]),
            Some("/azure/ @a\n"),
        );
        let out = found(&c);
        assert_eq!(out.len(), 1);
        assert!(!out[0].1.contains('\r'));
    }
}
