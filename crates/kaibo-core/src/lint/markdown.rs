//! The two markdown facts lint rules read from a page body: which lines sit
//! outside a fenced code block, and which wikilinks sit outside a code span.
//! Both exist so a rule never mistakes an example (`# a shell comment`,
//! `[[a-link-in-a-code-sample]]`) for the page's own structure.

/// Lines of `body` that are not inside a fenced code block, fence lines
/// excluded. A fence opens with three or more backticks or tildes and closes
/// with the same character at least as many times, so a block quoted inside a
/// wider fence stays one block. An unclosed fence runs to the end.
pub(super) fn lines_outside_fences(body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut open: Option<(char, usize)> = None;
    for line in body.lines() {
        let trimmed = line.trim_start();
        match (open, fence_of(trimmed)) {
            (None, Some(fence)) => open = Some(fence),
            (Some((open_char, open_len)), Some((ch, len)))
                if ch == open_char && len >= open_len && trimmed[len..].trim().is_empty() =>
            {
                open = None;
            }
            (None, None) => out.push(line),
            _ => {}
        }
    }
    out
}

fn fence_of(trimmed: &str) -> Option<(char, usize)> {
    let ch = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let len = trimmed.chars().take_while(|c| *c == ch).count();
    (len >= 3).then_some((ch, len))
}

/// The page basenames `body` links to with `[[target]]`, `[[target|alias]]`
/// or `[[target#heading]]`, in document order, wikilinks inside fenced code
/// blocks and inline code spans excluded. A target is trimmed and loses a
/// trailing `.md`; an empty target is dropped.
pub(super) fn wikilinks(body: &str) -> Vec<String> {
    lines_outside_fences(body)
        .into_iter()
        .flat_map(|line| wikilinks_in_line(&strip_code_spans(line)))
        .collect()
}

fn strip_code_spans(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('`') {
        out.push_str(&rest[..start]);
        let run = rest[start..].chars().take_while(|c| *c == '`').count();
        let after = &rest[start + run..];
        match closing_run(after, run) {
            Some(end) => rest = &after[end + run..],
            None => {
                out.push_str(&rest[start..start + run]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn closing_run(text: &str, run: usize) -> Option<usize> {
    let mut from = 0;
    while let Some(offset) = text[from..].find('`') {
        let start = from + offset;
        let len = text[start..].chars().take_while(|c| *c == '`').count();
        if len == run {
            return Some(start);
        }
        from = start + len;
    }
    None
}

fn wikilinks_in_line(line: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else {
            break;
        };
        let inner = &after[..end];
        let target = inner
            .split(['|', '#'])
            .next()
            .unwrap_or("")
            .trim_end_matches('\\')
            .trim();
        let target = target.strip_suffix(".md").unwrap_or(target);
        if !target.is_empty() {
            links.push(target.to_string());
        }
        rest = &after[end + 2..];
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_wikilink_is_found() {
        assert_eq!(
            wikilinks("See [[error-handling]] first."),
            ["error-handling"]
        );
    }

    #[test]
    fn an_alias_a_heading_anchor_and_an_md_suffix_are_stripped_from_the_target() {
        assert_eq!(
            wikilinks("[[a|Alias]] [[b#section]] [[c.md]] [[d\\|escaped-in-a-table]]"),
            ["a", "b", "c", "d"]
        );
    }

    #[test]
    fn a_wikilink_inside_an_inline_code_span_is_ignored() {
        assert_eq!(
            wikilinks("Write `[[page-name]]` to link, see [[real]]."),
            ["real"]
        );
    }

    #[test]
    fn a_wikilink_inside_a_double_backtick_span_is_ignored() {
        assert_eq!(wikilinks("``a ` [[hidden]] b`` [[shown]]"), ["shown"]);
    }

    #[test]
    fn an_unclosed_backtick_does_not_hide_the_rest_of_the_line() {
        assert_eq!(
            wikilinks("a stray ` tick [[still-a-link]]"),
            ["still-a-link"]
        );
    }

    #[test]
    fn a_wikilink_inside_a_fenced_block_is_ignored() {
        let body = "[[before]]\n```md\n[[inside]]\n```\n[[after]]";
        assert_eq!(wikilinks(body), ["before", "after"]);
    }

    #[test]
    fn a_tilde_fence_and_a_longer_outer_fence_hide_what_they_enclose() {
        let body = "~~~\n[[a]]\n~~~\n````\n```\n[[b]]\n```\n[[c]]\n````\n[[d]]";
        assert_eq!(wikilinks(body), ["d"]);
    }

    #[test]
    fn an_unclosed_fence_hides_the_rest_of_the_page() {
        assert_eq!(wikilinks("[[a]]\n```\n[[b]]"), ["a"]);
    }

    #[test]
    fn an_empty_wikilink_is_dropped() {
        assert_eq!(wikilinks("[[]] [[ ]] [[|alias]]"), Vec::<String>::new());
    }

    #[test]
    fn lines_outside_fences_drops_fence_lines_and_their_contents() {
        assert_eq!(
            lines_outside_fences("# Title\n```bash\n# comment\n```\ntext"),
            ["# Title", "text"]
        );
    }
}
