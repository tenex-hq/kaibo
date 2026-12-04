//! Rule registry: each rule declares an id and a check against one
//! already-parsed file. Adding a rule means adding a file
//! under this module plus one line in [`registry`] - there is no match arm
//! on rule id anywhere in this crate for a rule to fall out of.
//!
//! Rules stay compiled: what a config file can change is *which* rules run
//! ([`crate::config::LintConfig::disabled_rules`]) and *how they're
//! parameterised* (the other four [`crate::config::LintConfig`] fields),
//! never *what code runs*. [`registry`] builds every rule from that struct
//! and nothing else - no rule constructor here reads a path, an argument, or
//! anything parsed out of a page. That is deliberate and covered by
//! `crate::lint::tests::hostile_frontmatter_cannot_change_which_rules_run_or_how`:
//! a page in the corpus clone can put a `lint:` table in its own
//! frontmatter, but nothing under `crate::lint` ever looks at frontmatter
//! *before* the registry is built, so there is nothing for that table to
//! reach.

use regex::Regex;

use crate::config::LintConfig;
use crate::frontmatter::Frontmatter;
use crate::lint::Violation;
use crate::lint::markdown;

mod backlinks;
mod domain_registry;
mod frontmatter_contract;
mod heading_matches_title;
mod normative_schema;
mod orphans;
mod tags_kebab_case;

/// One markdown file, already read and parsed, handed to every rule.
///
/// `frontmatter` is `Err` when the frontmatter block itself failed to
/// parse - a page-level structural defect a rule reports as data, not
/// something this module papers over as an empty, well-formed block.
pub(crate) struct LintedFile {
    pub repo_relative_path: String,
    pub frontmatter: Result<Frontmatter, String>,
    pub body: String,
}

pub(crate) trait Rule {
    fn id(&self) -> &'static str;
    fn check(&self, file: &LintedFile) -> Vec<Violation>;
}

/// A rule that needs the whole page set at once: a cross-page link graph, or
/// the corpus's root files. Run by `kaibo lint` over a full-corpus run only,
/// never by `check_page`, which sees one page that is not on disk yet.
pub(crate) trait CorpusRule {
    fn id(&self) -> &'static str;
    fn check(&self, corpus: &Corpus) -> Vec<Violation>;
}

/// Everything a [`CorpusRule`] reads. `moc_sections` and `codeowners` are
/// `None` when the root file is missing, unreadable or resolves outside the
/// clone.
pub(crate) struct Corpus {
    pub pages: Vec<LintedFile>,
    pub domain_folders: Vec<String>,
    pub moc_sections: Option<Vec<String>>,
    pub codeowners: Option<String>,
}

impl Corpus {
    /// For each page, the other pages its wikilinks resolve to, by file stem.
    /// A link to a missing page or to the page itself resolves to nothing,
    /// and a stem shared by several pages resolves to all of them.
    pub(crate) fn link_graph(&self) -> Vec<Vec<usize>> {
        let mut by_stem: std::collections::BTreeMap<&str, Vec<usize>> = Default::default();
        for (index, page) in self.pages.iter().enumerate() {
            by_stem
                .entry(file_stem(&page.repo_relative_path))
                .or_default()
                .push(index);
        }
        self.pages
            .iter()
            .enumerate()
            .map(|(from, page)| {
                let mut targets: Vec<usize> = markdown::wikilinks(&page.body)
                    .iter()
                    .filter_map(|link| by_stem.get(link.as_str()))
                    .flatten()
                    .copied()
                    .filter(|to| *to != from)
                    .collect();
                targets.sort_unstable();
                targets.dedup();
                targets
            })
            .collect()
    }
}

pub(crate) fn file_stem(repo_relative_path: &str) -> &str {
    let name = repo_relative_path
        .rsplit('/')
        .next()
        .unwrap_or(repo_relative_path);
    name.strip_suffix(".md").unwrap_or(name)
}

pub(crate) fn domain_of(repo_relative_path: &str) -> &str {
    repo_relative_path
        .split('/')
        .next()
        .unwrap_or(repo_relative_path)
}

/// Build a [`Violation`] tagged with `rule`'s own id, so a rule
/// implementation never has to restate it.
pub(crate) fn violation(rule: &dyn Rule, path: &str, message: impl Into<String>) -> Violation {
    Violation {
        rule_id: rule.id().to_string(),
        path: path.to_string(),
        message: message.into(),
    }
}

pub(crate) fn corpus_violation(
    rule: &dyn CorpusRule,
    path: &str,
    message: impl Into<String>,
) -> Violation {
    Violation {
        rule_id: rule.id().to_string(),
        path: path.to_string(),
        message: message.into(),
    }
}

#[cfg(test)]
pub(crate) fn corpus_of(pages: &[(&str, &str)]) -> Corpus {
    Corpus {
        pages: pages
            .iter()
            .map(|(path, body)| LintedFile {
                repo_relative_path: path.to_string(),
                frontmatter: Ok(Frontmatter::default()),
                body: body.to_string(),
            })
            .collect(),
        domain_folders: Vec::new(),
        moc_sections: None,
        codeowners: None,
    }
}

/// Build the registry from `config`, minus any rule named in
/// `config.disabled_rules`. The only failure mode is a `tag_pattern` that
/// doesn't compile as a regex - a config mistake, reported by name rather
/// than panicking or silently falling back to the compiled default.
pub(crate) fn registry(config: &LintConfig) -> Result<Vec<Box<dyn Rule>>, String> {
    let tag_pattern = Regex::new(&format!("^(?:{})$", config.tag_pattern)).map_err(|err| {
        format!(
            "lint.tags_kebab_case.pattern {:?} is not a valid regex: {err}",
            config.tag_pattern
        )
    })?;

    let mut rules: Vec<Box<dyn Rule>> = vec![
        Box::new(frontmatter_contract::FrontmatterContractRule::new(
            config.required_frontmatter_keys.clone(),
            config.allowed_status.clone(),
            config.type_folder_overrides.clone(),
        )),
        Box::new(tags_kebab_case::TagsKebabCaseRule::new(tag_pattern)),
        Box::new(normative_schema::NormativeSchemaRule),
        Box::new(heading_matches_title::HeadingMatchesTitleRule),
    ];

    rules.retain(|rule| !config.disabled_rules.iter().any(|id| id == rule.id()));

    Ok(rules)
}

/// The whole-corpus rules, minus any named in `config.disabled_rules`.
pub(crate) fn corpus_registry(config: &LintConfig) -> Vec<Box<dyn CorpusRule>> {
    let mut rules: Vec<Box<dyn CorpusRule>> = vec![
        Box::new(backlinks::CrossDomainBacklinksRule),
        Box::new(orphans::OrphanPagesRule),
        Box::new(domain_registry::DomainRegistryRule),
    ];
    rules.retain(|rule| !config.disabled_rules.iter().any(|id| id == rule.id()));
    rules
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_config_builds_every_corpus_rule() {
        let ids: Vec<&str> = corpus_registry(&LintConfig::default())
            .iter()
            .map(|r| r.id())
            .collect();
        assert_eq!(
            ids,
            vec!["cross-domain-backlinks", "orphan-pages", "domain-registry"]
        );
    }

    #[test]
    fn a_disabled_rule_id_is_absent_from_the_corpus_registry() {
        let config = LintConfig {
            disabled_rules: vec!["orphan-pages".to_string()],
            ..LintConfig::default()
        };
        let ids: Vec<&str> = corpus_registry(&config).iter().map(|r| r.id()).collect();
        assert_eq!(ids, vec!["cross-domain-backlinks", "domain-registry"]);
    }

    #[test]
    fn the_default_config_builds_every_compiled_rule() {
        let rules = registry(&LintConfig::default()).unwrap();
        let ids: Vec<&str> = rules.iter().map(|r| r.id()).collect();
        assert_eq!(
            ids,
            vec![
                "frontmatter-contract",
                "tags-kebab-case",
                "normative-schema",
                "heading-matches-title",
            ]
        );
    }

    #[test]
    fn a_disabled_rule_id_is_absent_from_the_registry() {
        let config = LintConfig {
            disabled_rules: vec!["tags-kebab-case".to_string()],
            ..LintConfig::default()
        };
        let rules = registry(&config).unwrap();
        assert!(!rules.iter().any(|r| r.id() == "tags-kebab-case"));
        assert_eq!(rules.len(), 3);
    }

    #[test]
    fn disabling_every_rule_leaves_an_empty_but_valid_registry() {
        let config = LintConfig {
            disabled_rules: vec![
                "frontmatter-contract".to_string(),
                "tags-kebab-case".to_string(),
                "normative-schema".to_string(),
                "heading-matches-title".to_string(),
            ],
            ..LintConfig::default()
        };
        let rules = registry(&config).unwrap();
        assert!(rules.is_empty());
    }

    #[test]
    fn an_unrecognised_disabled_rule_id_is_silently_ignored_not_an_error() {
        // Naming a rule that doesn't exist (a typo, a rule renamed since)
        // is not grounds to fail every lint run - `retain` just never
        // matches it.
        let config = LintConfig {
            disabled_rules: vec!["no-such-rule".to_string()],
            ..LintConfig::default()
        };
        let rules = registry(&config).unwrap();
        assert_eq!(rules.len(), 4);
    }

    #[test]
    fn an_invalid_tag_pattern_regex_fails_the_registry_by_name_not_a_panic() {
        let config = LintConfig {
            tag_pattern: "[unclosed".to_string(),
            ..LintConfig::default()
        };
        let Err(err) = registry(&config) else {
            panic!("expected an invalid tag_pattern to fail the registry");
        };
        assert!(err.contains("[unclosed"));
    }

    #[test]
    fn the_configured_tag_pattern_is_anchored_to_the_whole_tag_before_the_rule_sees_it() {
        // Deliberately a substring-only pattern: unanchored, "[a-z]+" would
        // accept any tag containing a lowercase run. `registry` wraps it as
        // `^(?:pattern)$`, so a tag with characters outside the pattern is
        // still rejected.
        let config = LintConfig {
            tag_pattern: "[a-z]+".to_string(),
            ..LintConfig::default()
        };
        let rules = registry(&config).unwrap();
        let tags_rule = rules.iter().find(|r| r.id() == "tags-kebab-case").unwrap();

        let file = LintedFile {
            repo_relative_path: "kaibo/reference/page.md".to_string(),
            frontmatter: Ok(Frontmatter {
                tags: Some(vec!["9abc".to_string()]),
                ..Default::default()
            }),
            body: String::new(),
        };
        assert_eq!(tags_rule.check(&file).len(), 1);
    }
}
