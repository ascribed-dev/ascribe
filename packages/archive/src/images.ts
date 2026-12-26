// The larger pictures of an archive's pages. `ascribe versions export`,
// `ascribe export`, and `ascribe preview` write this script, bundled, as the
// folder's `images.js`, and a `<script>` for it in the head of each page,
// unless the project sets `[images] enlarge = false`. It's the element
// library's own (`packages/elements/src/enlarge.ts`, element contract §13),
// which published sites run as part of the library's script: an archive's
// pages don't load that script, so they load this part alone. An archive's
// `<main>` is all documentation, so every picture in it can open, one
// written as raw HTML too, not only those the site output marks.
import { start } from "../../elements/src/enlarge.js";

if (typeof document !== "undefined") start(document, "main img");
