Image attributes ([SPEC §5.3]({repo}/blob/main/SPEC.md#53-images)), which keys may appear in an attribute block after an image and their types, and `enlarge`, whether a reader can open a picture larger, fitted to the window.

@snippet: code:examples/content-models/full.toml#images

@include: ../../_generated/content-model-images.md

Alt text and titles aren't attributes; they use CommonMark's syntax ([SPEC §5.3]({repo}/blob/main/SPEC.md#53-images)). Presentation choices aren't image attributes either. Keys HTML already uses on `<img>` (`src`, `alt`, `title`, and its global attributes) are rejected (`model-attribute-reserved`), since the site output writes image attributes onto the `<img>` element ([SPEC §7.2]({repo}/blob/main/SPEC.md#72-declarations)). With `enlarge` on ([A picture shown smaller than its file](../../writing/inline.md#a-picture-shown-smaller-than-its-file)), the site output gives each image an empty `data-ascribe-enlarge` too, the last attribute of its marker ([element contract §13]({repo}/blob/v{version}/packages/elements/CONTRACT.md#13-a-picture-opened-larger)).
