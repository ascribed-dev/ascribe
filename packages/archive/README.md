# @ascribed/archive

The search script of an archive that `ascribe versions export` writes: the box at the top of each page's sidebar, which searches the archive's `search-index.js` from a folder opened from a disk, with nothing fetched from anywhere else. It's private, and isn't published: the binary carries a bundled copy, `crates/ascribe-emit/src/archive/search.js`, which every archive one version of Ascribe writes has. `ascribe preview` writes the same script beside its pages, with `data-label` on the sidebar's `<script>` naming the build the box searches, and one more of its own, `reload.js`, that an archive doesn't have. Every page of either also loads `images.js`, which lets a reader open a picture larger, unless the project sets `[images] enlarge = false`.

- `src/search.ts`: which pages and headings a query finds, best first, and the words around each match.
- `src/index.ts`: the box, drawn where the sidebar's `<script>` is, and the index, loaded the first time the box is used.
- `src/images.ts`: the larger pictures, bundled as `crates/ascribe-emit/src/archive/images.js`. It's the element library's own, `packages/elements/src/enlarge.ts` (element contract §13), which published sites run as part of the library's script; an archive's pages don't load that script, so they load this part alone, from their head. `test/images.test.ts` tests it in jsdom.
- `src/reload.ts`: `ascribe preview`'s reload, bundled as `crates/ascribe-emit/src/archive/reload.js`. Each page of the preview loads it from its head; it fetches the folder's `reload-stamp.txt` twice a second, and when the stamp changes, reloads the page at the place it was read.

After changing any, rewrite the crate's copies:

```sh
pnpm --filter @ascribed/archive embed
```

`test/embedded.test.ts` fails while a copy differs. The archive contract's section 6, `docs/content/contracts/archive.md`, says what the index holds and how a query is answered, and [decision #502j](../../project-docs/decisions/502j-archive.md) why.
