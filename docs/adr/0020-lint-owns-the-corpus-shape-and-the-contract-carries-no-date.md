---
status: accepted
---

# 0020. Lint owns the corpus shape, and the contract carries no date

**Decided** 2026-12-04

## Context

An audit of a real knowledge corpus (72 pages) found three kinds of drift that
no check caught. 36 pages carried an `updated:` date older than their last
meaningful edit, so the field said nothing a reader could rely on. Pages linked
across domains one way only, and a page could sit with no inbound link at all.
The root `_index.md`, the domain folders and `CODEOWNERS` were kept in step by
hand, and a section summary read as a page inventory that went stale the day a
page was added.

The first fix tried was a script in the corpus repository's own CI. That puts
the definition of a kaibo corpus in every corpus, copied and free to diverge,
when it is one product's contract.

## Decision

**Rules that define what a corpus is belong in `kaibo lint`.** The corpus
repository wires `kaibo lint` into CI and carries no rule of its own.

**`updated` leaves the contract.** "Last meaningful edit" is a judgment, not a
decidable fact, so no rule can hold it true. Git history is the date. Lint no
longer requires the key, `contribute apply` no longer writes or bumps it, and a
page that still carries one is not a violation: unknown keys already pass
through lint untouched ([0017](0017-the-conformance-schema-is-decidable-only.md)
keeps the schema to decidable checks), and rejecting this one would only force
a mass edit for no gain.

**Four decidable rules join the registry.**

- `cross-domain-backlinks`: a wikilink from one domain to another is answered
  by a link back. Reported on the linking page, once per target.
- `orphan-pages`: every page has an inbound wikilink from another page. A
  corpus of one page is exempt.
- `heading-matches-title`: one H1, equal to the frontmatter `title` after
  trimming whitespace and nothing else. ATX headings only, outside fenced code.
- `domain-registry`: each domain folder has a `## <domain>` section in
  `_index.md` and a `CODEOWNERS` line, and each section has a folder.

Links inside code spans and fenced blocks count as examples, not links.

**The three corpus-wide rules run only on a whole-corpus `lint`.** They need
every page at once, so a run given paths, and the single not-yet-written page
`contribute apply` checks, skip them. `heading-matches-title` is per page and
runs everywhere, so `apply` now writes `# <title>` itself.

**An index summary states scope, not inventory.** "1-2 sentences on what the
domain covers; no page counts or page lists." Lint cannot check this, so it
stays a review rule.

## Consequences

- Breaking for corpora: a page whose H1 is missing or differs from its title
  now fails lint, and a corpus whose `_index.md`, folders and `CODEOWNERS`
  disagree, or with a one-way cross-domain link or an unlinked page, fails.
  Nothing released depended on `updated`, so it is removed without a
  compatibility path.
- `Frontmatter` no longer types a date; a leftover `updated` round-trips as an
  unknown key.
- A corpus that wants a rule off lists it in `disabled_rules`, as before.

## Rejected

- **A corpus-side script for these checks.** One definition per corpus, drifting
  apart; the product already owns the rule registry.
- **Rejecting a stray `updated:`.** It would turn a harmless leftover into a
  required mass edit.
- **Keeping `updated` and checking it against git.** It would make lint read
  history, and the date would still only restate what git already knows.
- **Normalising titles before comparing** (case, inner whitespace, trailing
  punctuation). Each normalisation hides a real mismatch between what a reader
  sees in a citation and what the page says; exact after trimming is the
  rule a contributor can predict.
