---
type: reference
title: "How `ascribe search` ranks sections"
description: "The rules that order the sections `ascribe search` lists, best first: words as written, a heading that is the query, where and how often the words are, endings, typos, synonyms, and page types that come after."
---

By default, [`ascribe search`](search.md#sections-best-first) lists sections best first. These are the rules that order them. `--order path` reads none of them: it lists [every place, in path order](search.md#every-place-in-path-order).

## What comes first, whatever the scores

Two kinds of section come before the rest, whatever their scores. Among them, and after them, the rules in [How a section scores](#how-a-section-scores) order the sections.

- **A word as written.** A word typed with a character ranking drops, joined to its letters, as `depth=`, `--depth`, `depth()`, or `llms.txt`, or typed in backticks, as `` `depth` ``, is also looked for as written, as a phrase in quotes is: inside longer words too, unless `--word`.
- **A section with a word as written comes first.** A section that has it as written comes before every section that has only its words: `ascribe search depth=` lists the section that names `depth=` once in a long list of options before the short sections that say "the depth".
- **More words as written come before fewer.** A section with more such words as written comes before one with fewer; among those, the rules below order them, and sections with only the words still match, after them.
- **A sentence's ending.** A sentence's ending, as in `depth?`, is left off unless the word is in backticks, and a word of letters, digits, and apostrophes, as `what's`, is read only as its words.
- **A heading that is the whole query.** A section whose own heading is the query, word for word as this page reads words, comes before every section whose heading isn't: `ascribe search "save and restore"` lists the section headed "Save and restore" first, though another page says "save" and "restore" more often. The same holds for a page's title, for the page's first section.
- **How a heading is read as the query.** Case is ignored unless `--case`, words are read with their endings as [Word endings](#word-endings) says, and the common words are left out, unless they're all the query or all the heading has, so `save restore` is the same query.
- **The heading's words in order.** The words must be in the heading's order, and a heading with another word isn't the query.

## How a section scores

- **Where the words are.** A word in the page's title, its description, or the section's heading counts three times as much as one in the text.
- **How many of the words.** A section's score is multiplied by how many of the query's words it has, so one with every word comes before one with a single word many times.
- **How rare a word is.** A word few sections have counts for more than one most have, and a word counts for less in a long section than in a short one. This is BM25, the measure most search engines start from.
- **Long pages.** On a page with more than 20,000 characters of text, a section also scores the headings it's under, where a word counts one and a half times as much as in the text, and the first 40 words of the subject it's in: the text under the outermost of those headings, which counts as the text does.
- **A long page's headings, by example.** So `### Why we dropped them`, under `## Storage lockers`, is found by "storage lockers", and JSON lists those words in its `has`.
- **The page's own heading.** A heading that opens the page with every other heading under it, as a file's one `#` heading is, names the page as its title does, and counts for neither.

## How words are read

### Word endings

- **Word endings.** A word scores for itself with a simple English ending, `-ing`, `-ed`, `-es`, or `-s`: `sign` for "signs", "signed", and "signing".
- **A doubled letter.** A doubled letter before `-ed` or `-ing` counts once, so `drop` scores for "dropped" and `run` for "running", but a doubled `l`, `s`, or `z` stays, as in "called" and "missed".
- **Endings taken off as written.** Otherwise the endings are taken off as written, so a word ending in `e` doesn't always score for its plural: `pages` is read as `pag`, apart from `page`.
- **Whole words.** Words are scored whole, so `sync` doesn't score for "synchronize". Both are still listed, after the ranked sections, as [Sections with a score of 0](#sections-with-a-score-of-0) says.

### Typos

- **Typos.** A word of four or more letters that no section has is read as a typo: as the words the sections have that one edit makes it, an edit being a letter added, taken away, changed, or swapped with the next, or two edits from eight letters.
- **How a typo scores.** A typo is read as at most three words, those the most sections have first, and a section scores for one of them a little less than for the word itself.
- **What a typo says.** `ascribe search webhoks --config examples/quill` finds "webhooks", and the text ends with `No section has webhoks: searched for webhook in its place.`, which JSON gives as `corrected`.
- **What isn't read as a typo.** A word the sections have is never read as another, and neither is a word with a digit, such as `ASC999` or `2031`, since one digit off is another code or number.
- **Only single words are typos.** Only single words are read as typos, not a word joined to another such as `llms.txt` or a phrase in quotes; with `--case`, a difference of case isn't an edit; and path order reads no typos.

### Synonyms

- **Synonyms.** A project can list its readers' words for its own in [`[search] synonyms`](../content-model/output.md#181-search), such as `swagger = ["openapi"]`. A query word that's listed, read as ranking reads words, also finds the words listed for it, and it's never read as a typo. A list helps with the words an author knows readers use, such as a product's old names; it isn't a fix for every word.
- **How a synonym scores.** A section scores for one of the words listed for a query word a little less than for the word itself.
- **Where synonyms aren't read.** A phrase in quotes reads no synonyms, and path order reads none.

### Common words, phrases, and case

- **Common words.** Common English words outside quotes, such as `how`, `why`, and `the`, help a section that has them rank higher, but a section doesn't match by them alone, unless they're all the query has.
- **Phrases.** A phrase in double quotes is matched as written, as in path order, so `"page type"` finds "page types" too, unless `--word`, which keeps it to where it's whole.
- **Case.** Case is ignored unless `--case`.

## Sections with a score of 0

Every section path order would find is listed too: after the ranked ones, in path order, are those where a block has every word only inside longer words, such as `rule` in "rules" (which the endings read as `rul`), with a score of 0. When neither finds anything, the answer is path order's, and says so.

## Page types that come after

A page type can come after the others. A project that keeps old pages beside its live ones, such as finished studies that speak of the same things at length, sets `search = "after"` on their type in [`[types.<name>]`](../content-model/types.md#41-page-types).

A section of those pages comes after every section of the other types that has at least as many of the query's words, and no further, each group best first, with its own sections path order finds at its end. They're still found, and still listed when nothing else matches.

So with one word, or when every match has every word, they all come after the others. But with `ascribe search "offline sync retired"`, a record's section that has all three words isn't moved below a guide that has only one of them: it comes where its score puts it, as on a page of any other type.

A section whose heading or title is the whole query, or that has more of the query's words as written, isn't moved: the rules above order it with the rest.

When the list ends with sections of those types below a section of another type, the text marks where that run starts with a line naming their types, such as ``From pages of type `record`:``, and so does `--summary` among its pages. A section of those types left among the others has no line, so a section of another type is never listed under it.

When `--limit` cuts them all off, the line after the total says how many sections match on those pages. Three sections of a page are still listed before the rest are folded.

JSON gives each section its page's `type`. Path order is the same whatever a type sets.
