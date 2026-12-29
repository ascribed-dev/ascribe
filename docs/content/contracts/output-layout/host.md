---
type: reference
title: "Output-layout contract: headers and the host's files"
nav-label: "Headers and the host's files"
description: "The format of `_ascribe/headers.json` and the files in `_ascribe/host/`: the response headers and redirect rules a host is given."
---

Part of the [output-layout contract](../output-layout.md), which says where each file is written, who owns it, and how a build replaces it.

## 1.4 The headers

The site output holds `_ascribe/headers.json`: the response headers the build's files need from the host, as rules, each a path and the headers it gets. It's `generated` in the manifest, and written for every build, with an empty list when the build publishes no Markdown versions and no permalinks, so a consumer can tell "no rules" from an Ascribe that doesn't write the file.

The host sends these headers for two kinds of file:

- A Markdown version ([content-model contract §15](../content-model/output.md#15-consumer)) has no head to carry what its page's head says.
- A help entry's own addresses ([§1.7](help.md#17-the-help-file)) are read by a product on another origin.

The host is the site's. With `[consumer] host = "netlify"`, the build writes the rules in Netlify's format too ([§1.9](#19-the-hosts-files)), which `@ascribed/astro` places at the site's root, and a site built another way reads the list.

```json
{
  "version": 1,
  "headers": [
    {
      "path": "/docs/guides/install.md",
      "headers": { "Link": "<https://docs.example.com/docs/guides/install/>; rel=\"canonical\"" }
    },
    {
      "path": "/docs/internal/runbook.md",
      "headers": {
        "Link": "<https://docs.example.com/docs/internal/runbook/>; rel=\"canonical\"",
        "X-Robots-Tag": "noindex"
      }
    }
  ]
}
```

| Field | Meaning |
|---|---|
| `version` | The file's format version: `1`. A reader rejects versions it doesn't know. |
| `headers` | One rule for each page's Markdown version, and one for each of each help entry's addresses, its JSON's and its Markdown's, sorted by `path`. |
| `headers[].path` | The path the rule is for, from the host's root, matched exactly and never as a pattern: the page record's `markdown` ([§1.3](pages.md#13-the-page-records)), or a help entry's address ([§1.7](help.md#17-the-help-file)). |
| `headers[].headers` | Each header's value, keyed by its name, sorted by name. For a Markdown version, `Link` is `<canonical>; rel="canonical"`, the page's own address from its record, so a search engine lists the page and not its Markdown version. `X-Robots-Tag` is the rule the page's head gives a crawler: `noindex` for a page that's `unlisted`, `nosnippet` for one that's `unquoted`, and absent for one that's `listed`. For a help entry's addresses, `Access-Control-Allow-Origin` is `*`, since the text is already public and a product on any origin may read it, and the JSON's `Link` is `<markdown>; rel="alternate"; type="text/markdown"`, the path of the same entry as Markdown. |

Whatever answers a request for a page's Markdown sends the same headers, whether it serves the file or answers the page's own address asked for with `Accept: text/markdown`. A later version may add keys to the file, or more headers to a rule; it doesn't change these. The redirects are in a file of their own ([§1.8](addresses.md#18-the-redirects)).

## 1.9 The host's files

With `[consumer] host` ([content-model.md §15](../content-model/output.md#15-consumer)), the site output holds the host's own files in `_ascribe/host/`, each `generated` in the manifest, for whatever deploys the site to copy to the root of what's deployed. `@ascribed/astro` reads them, merges every project's, and writes them at the built site's root. Without `host`, the folder isn't written.

With `host = "netlify"`:

- `_ascribe/host/_redirects` has these lines, in this order. Netlify uses the first rule that matches, and matches a rule with or without a final `/`.
  1. A line for each pair of [§1.8](addresses.md#18-the-redirects), in its order: `from`, `to`, and `status`, separated by a space.
  2. A line for each `gone` address, in its order: `path`, `page`, and `404`, which serves the page at the address with that status.
  3. For a build that isn't an older line, the rules for each name in the permalinks file ([§1.2](addresses.md#12-the-permalinks-list)), sorted by name, at its address. `!` forces each past the forwarding page at the address. An address a pair of [§1.8](addresses.md#18-the-redirects) already has gets none.
     - For each of `dimensions`, in the content model's order: the address, `<dimension>=:<dimension>`, the address again, and `200!`, which serves the forwarding page for an address with that parameter, so its script takes the reader's choice.
     - Then the address, `route` with `#` and `fragment` when there is one, and `301!`.
     - A name in `removed` has one line instead: the address, the address again, and `410!`, which serves its page, saying why, with that status.
- `_ascribe/host/_headers` has each rule of [§1.4](#14-the-headers), in its order: the path on a line of its own, then each header indented by two spaces, as `Name: value`.

```text
/docs/guides/keys/ /docs/security/keys/ 301
/docs/guides/keys.md /docs/security/keys.md 301
/docs/reference/legacy-sync/ /docs/_ascribe/gone/reference/legacy-sync/ 404
/docs/go/connect/ pm=:pm /docs/go/connect/ 200!
/docs/go/connect/ /docs/install-agent/#connect 301!
/docs/go/legacy-sync/ /docs/go/legacy-sync/ 410!
```
