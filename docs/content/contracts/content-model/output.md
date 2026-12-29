---
type: reference
title: "`ascribe.toml` format contract: where pages are published"
nav-label: "Where pages are published"
description: "The normative contract for the content model's consumer, builds, listing, crawlers, search, and permalinks."
---

Part of the [`ascribe.toml` format contract](../content-model.md), whose [contents](../content-model.md#contents) list every section. What these keys are for, with examples, is in the reference's [where pages are published](../../content-model/output.md).

## 15. `[consumer]`

@include: ../../_fragments/content-model/consumer.md

@include: ../../_generated/content-model-consumer.md

**Rules** (§25.7): each key MUST have a value the profile supports, and under `astro`, `html` MUST be `true` (`model-consumer-unsupported`). `site` MUST be an absolute `http` or `https` URL with no path, query, or fragment (`model-consumer-site`). `base-path` MUST start with `/` (`model-consumer-base-path`), and so MUST `permalink-path` (`model-consumer-permalink-path`), whose missing final `/` is added; the site output's `_ascribe/permalinks.json` gives it as `path` ([output-layout contract §1.2](../output-layout/addresses.md#12-the-permalinks-list)). `agents` left out MUST be read as `true` when `site` is set and `false` when it isn't; an explicit `agents = true` MUST come with `site` (`model-consumer-agents-site`). `host` MUST be `"netlify"` (`model-invalid-value`); with it, the compiler MUST write the host's files in each build's `_ascribe/host/` ([output-layout contract §1.9](../output-layout/host.md#19-the-hosts-files)), and without it MUST NOT. The compiler MUST write each build's `_ascribe/headers.json` ([§1.4](../output-layout/host.md#14-the-headers)) and `_ascribe/redirects.json` ([§1.8](../output-layout/addresses.md#18-the-redirects)) whatever it says. `headers` isn't a key: it's `model-unknown-key`, whose message names `host`.

**Heading ids, image attributes, and assets** (SPEC §9.5) have no keys: the profile fixes them. Under `astro`, heading ids and image attributes MUST be written as the `<ascribe-attributes>` markers of the [site-render contract](../site-render.md), and assets placed as the [asset contract](../assets.md) says.

**Routes** (the `astro` profile, verified against Astro). A page's route MUST be, in order: `base-path`; the page's path from the content root without `.md`, each segment slugged as Astro's content loader slugs an entry id, and without a final `index` segment (`guides/index.md` is `/guides/`); and a final `/` when `trailing-slash` is `"always"`. The route of the root `index.md`, entry id `index`, is `base-path`, without its final `/` under `"never"` unless it's `/`. When two pages have one entry id (`My File.md` and `my-file.md`, or `index.md` and `index/index.md`), `ascribe build --emit site` MUST fail, naming both. `link-route` and its fix MUST map a route back to its page with the same router. Source files contain no routes (SPEC §5.2).

**The outputs for agents** (`agents`, `true` by default with a `site`). The plain Markdown output becomes what a site publishes for agents, laid out so that copying it to `base-path` publishes it. Where each of its files goes and what it holds, `llms.txt` included, is the [output-layout contract §1.1](../output-layout.md#11-inside-an-emitter-root).

@include: ../../_fragments/content-model/consumer-astro-settings.md

---

## 16. `[builds.<name>]`

@include: ../../_fragments/content-model/builds.md

**Rules** (§25.7): build names MUST differ ignoring case (`model-build-name-case`). A versioned build's target MUST have a live line in `[releases]`, and the build MUST NOT also filter (`model-build-versions`). A filter's version MUST be given exactly when its target is versioned (`model-build-filter-version`). A build that filters for a target its own selection excludes is a warning (`model-build-filter-excluded`).

---

## 17. `[listing]`

@include: ../../_fragments/content-model/listing.md

**Rules** (§25.12): each value MUST be one of `listed`, `unquoted`, and `unlisted` (`model-invalid-value`). A key of `[listing.folders]` MUST be a path from the content root ending in `/`, without `.` or `..` parts or a pattern's characters, of a folder that exists by its exact name (`model-listing-folder`, a filesystem rule), and a key of `[listing.types]` a page type the model declares, or `page` when it declares none (`model-listing-type`). A rule MUST NOT be looser than a folder's it's under, or than `default` (`model-listing-looser`), and the table MUST have no other key (`model-unknown-key`). A page looser than a rule it's under is checked with the project, not by the loader: SPEC §8.2's `listing-loosened`.

`older-lines` is held to `default` by `model-listing-looser`, as a folder's and a type's rules are. A page looser than `older-lines`, which only an older line's pages are under, is SPEC §8.2's `listing-loosened-in-line`.

---

## 18. `[crawlers]`

@include: ../../_fragments/content-model/crawlers.md

**Rules** (§25.11): each of `lines` MUST be a string (`model-wrong-type`) of one line (`model-crawlers-line`), not empty (`model-empty-text`). `training`, `search`, and `on-request` MUST each be `"allow"` or `"disallow"` (`model-invalid-value`). A crawler a `User-agent` line of `lines` names, compared without case, MUST NOT be one a disallowed purpose names, nor one an earlier group of `lines` names (`model-crawlers-named-twice`), where consecutive `User-agent` lines open one group and `*` is never counted. The table MUST have no other key (`model-unknown-key`). A line is otherwise not validated: one that isn't a `User-agent`, `Allow`, or `Disallow` line MUST be written as it is, and `ascribe check` reads only the lines it can.

The crawlers of each purpose are data Ascribe ships, each with its operator, the operator's page about it, and the day it was read; a release MAY add to them. A disallowed purpose's group MUST name every one Ascribe knows of it.

---

### 18.1 `[search]`

@include: ../../_fragments/content-model/search.md

**Matching.** A key MUST be matched to a word of a query outside quotes as ranking by relevance reads both: case folded, and a simple English ending taken off. Each of its words MUST then also be searched for, read as ranking reads text, a phrase as its words in order, and score less than the query word itself. A word with synonyms MUST NOT be read as a typo. A phrase in quotes, and path order, MUST NOT read synonyms. A project without the table MUST search as if synonyms weren't there.

**Rules** (§25.14): each key MUST be one word, of letters and digits only, and its value an array of strings (`model-wrong-type`) that isn't empty, none of them the key itself compared without case (`model-search-synonym`), each with a letter or a digit (`model-empty-text`). `[search]` MUST have no other key (`model-unknown-key`).

---

## 19. `[permalinks]`

None. A permalink's record, retired or moved, is an entry of `ascribe.addresses` keyed `go:<name>` (SPEC §7.10), and `[permalinks]` is a replaced key: a loader MUST report it as an error at the key (`model-unknown-key`), whose fix says that `ascribe addresses init` moves its entries.
