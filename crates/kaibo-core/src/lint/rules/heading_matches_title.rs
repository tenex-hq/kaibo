//! A page has exactly one H1 and it equals the frontmatter `title`, compared
//! exactly after trimming surrounding whitespace. Only ATX headings (`# x`)
//! count, and a `#` line inside a fenced code block is not a heading. A page
//! whose frontmatter is unparseable or has no `title` is left to
//! `frontmatter-contract`.

use super::{LintedFile, Rule, violation};
use crate::lint::Violation;
use crate::lint::markdown;
use crate::trust;

pub(crate) struct HeadingMatchesTitleRule;

impl Rule for HeadingMatchesTitleRule {
    fn id(&self) -> &'static str {
        "heading-matches-title"
    }

    fn check(&self, file: &LintedFile) -> Vec<Violation> {
        let Ok(fm) = &file.frontmatter else {
            return Vec::new();
        };
        let Some(title) = fm.title.as_deref().map(str::trim).filter(|t| !t.is_empty()) else {
            return Vec::new();
        };

        let h1s: Vec<&str> = markdown::lines_outside_fences(&file.body)
            .into_iter()
            .filter_map(h1_text)
            .collect();
        let safe_title = trust::strip_control_chars(title);
        let report = |message: String| violation(self, &file.repo_relative_path, message);

        match h1s.as_slice() {
            [] => vec![report(format!("page has no H1, expected `# {safe_title}`"))],
            [only] if *only == title => Vec::new(),
            [only] => vec![report(format!(
                "H1 {:?} does not match title {safe_title:?}",
                trust::strip_control_chars(only)
            ))],
            [first, extra @ ..] => {
                let mut out = Vec::new();
                if *first != title {
                    out.push(report(format!(
                        "H1 {:?} does not match title {safe_title:?}",
                        trust::strip_control_chars(first)
                    )));
                }
                out.extend(extra.iter().map(|h1| {
                    report(format!(
                        "more than one H1: extra {:?}",
                        trust::strip_control_chars(h1)
                    ))
                }));
                out
            }
        }
    }
}

fn h1_text(line: &str) -> Option<&str> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = line[indent..].strip_prefix('#')?;
    (rest.is_empty() || rest.starts_with([' ', '\t'])).then(|| rest.trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontmatter::Frontmatter;

    fn file(title: Option<&str>, body: &str) -> LintedFile {
        LintedFile {
            repo_relative_path: "kaibo/reference/page.md".to_string(),
            frontmatter: Ok(Frontmatter {
                title: title.map(str::to_string),
                ..Default::default()
            }),
            body: body.to_string(),
        }
    }

    fn messages(file: &LintedFile) -> Vec<String> {
        HeadingMatchesTitleRule
            .check(file)
            .into_iter()
            .map(|v| v.message)
            .collect()
    }

    #[test]
    fn a_single_h1_equal_to_the_title_passes() {
        assert!(messages(&file(Some("A page"), "\n# A page\n\nBody.")).is_empty());
    }

    #[test]
    fn surrounding_whitespace_is_trimmed_on_both_sides() {
        assert!(messages(&file(Some("  A page "), "#   A page  \nBody.")).is_empty());
    }

    #[test]
    fn a_different_h1_reports_both_texts() {
        let found = messages(&file(Some("A page"), "# Another page\nBody."));
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("\"Another page\""));
        assert!(found[0].contains("\"A page\""));
    }

    #[test]
    fn a_difference_in_case_or_inner_spacing_is_a_mismatch() {
        assert_eq!(messages(&file(Some("A page"), "# a page")).len(), 1);
        assert_eq!(messages(&file(Some("A page"), "# A  page")).len(), 1);
    }

    #[test]
    fn a_page_without_an_h1_is_reported() {
        let found = messages(&file(Some("A page"), "## Only a subheading\nBody."));
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("no H1"));
    }

    #[test]
    fn a_second_h1_is_reported_with_its_text() {
        let found = messages(&file(Some("A page"), "# A page\n\n# Second\n"));
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("\"Second\""));
        assert!(found[0].contains("more than one H1"));
    }

    #[test]
    fn a_hash_line_inside_a_fenced_block_is_not_a_heading() {
        let body = "# A page\n\n```bash\n# install it\n```\n";
        assert!(messages(&file(Some("A page"), body)).is_empty());
    }

    #[test]
    fn a_hash_without_a_following_space_is_not_a_heading() {
        let body = "# A page\n#hashtag\n";
        assert!(messages(&file(Some("A page"), body)).is_empty());
    }

    #[test]
    fn a_page_with_no_title_is_left_to_the_frontmatter_contract() {
        assert!(messages(&file(None, "# Anything")).is_empty());
    }

    #[test]
    fn a_page_whose_frontmatter_did_not_parse_is_left_to_the_frontmatter_contract() {
        let f = LintedFile {
            repo_relative_path: "kaibo/reference/page.md".to_string(),
            frontmatter: Err("bad yaml".to_string()),
            body: String::new(),
        };
        assert!(messages(&f).is_empty());
    }

    #[test]
    fn a_control_character_in_the_heading_cannot_forge_a_line_of_output() {
        let found = messages(&file(Some("A page"), "# Evil\rinjected: line"));
        assert_eq!(found.len(), 1);
        assert!(!found[0].contains('\r'));
    }
}
