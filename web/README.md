# imgpipe browser editor

**Build, preview and export [imgpipe](../README.md) pipelines in your browser.**
Images never leave the browser.

[Live demo](https://imgpipe.skm.tools) · [Project](../README.md) · [API reference](https://docs.rs/imgpipe)

## Try it

1. Open the [editor](https://imgpipe.skm.tools) and choose **Try sample image**.
2. Choose **Add step** → **Rotate**. The landscape photo turns 90 degrees.
3. Switch between **Original** and **Preview**, then choose **Download**.
4. Choose **Export JSON** to reuse the pipeline with the [CLI](../crates/imgpipe-cli/README.md).

## Run locally

From the repository root with [devenv](https://devenv.sh) installed:

```bash
devenv up web:serve
```

Open the URL printed by `dx` (normally `http://127.0.0.1:8080`). You should see
**Drop an image here**. Restart the server after changing the worker.

### Fonts

`just web fonts` prepares the fonts in `web/fonts/` as part of the web build.
The browser uses variable Inter (WOFF2). The worker embeds regular Anton and
Oswald (TTF, weight 400). Fontsource supplies a file per character subset;
`pyftmerge` combines them into one face per overlay font. To render an exported
pipeline with the same fonts, pass `--font anton=web/fonts/anton.ttf --font
oswald=web/fonts/oswald.ttf` to `imgpipe run` from the repository root.

Edit [fontsource.toml](fontsource.toml) and run `fontsource sync` in `web/`
(`fontsource sync --update` to refresh versions). Commit the manifest and
[lockfile](fontsource.lock). Local builds use `fontsource sync --locked` and
Nix uses the same lockfile via `fetchFonts`. The Rust integration tests keep
their own fixtures, including variable Oswald for testing weight selection.

## How it works

Drop an image onto the empty preview, choose **Upload image**, or **Try sample image**.
The pipeline starts empty. Use **Add step** to build it. Drag the handles or focus one
and use the arrow keys to reorder steps. **Import JSON** reads version 1 pipeline files;
**Export JSON** saves enabled steps. For example:

```json
{"version":1,"steps":[{"op":"resize","max_long_side":1280},{"op":"sharpen","amount":0.3}]}
```

Upload or drop a PNG, JPEG or WebP (up to 32 MiB and 32 megapixels). **Auto preview**
updates the result as you edit. Turn it off to run expensive pipelines manually with
**Render preview**. The last successful preview stays visible while you edit, and
downloads are available only for the current settings. Compare with **Original** and
download the rendered bytes as PNG, JPEG (quality 90) or lossless WebP. Changing format
reuses the rendered pixels when available. Text steps can use the `anton` and `oswald` fonts. CLI `outputs` variants
are preserved in exported JSON; run them with the CLI.

Use **Remove image** (×) to return to the empty preview, or upload another image to
replace it. Both keep your pipeline. If you haven’t downloaded the current result,
the editor asks for confirmation first.

At 100% the whole image fits in the preview. Zoom in with **+**, then drag or swipe
to pan. Click the zoom percentage to fit the image again.

Expand **Crop** or **Text** and choose **Edit on canvas** to see the image entering
that step. Drag a box to move it, resize with its handles, or enter coordinates in
pixels or percentages. In **Free** mode, hold Shift while resizing to keep the crop's
proportions from the start of the drag. **Original** locks the step input's aspect ratio.
For text, select a box on the image or from the list. Hold Alt while moving either a
crop or text box to bypass center and edge snapping.
Arrow keys move a focused box by one pixel (Shift for ten). **Apply** (Enter) commits
the draft and resumes your preview mode; **Cancel** (Escape) discards it.

Use **Position** in Crop or Resize (Box with Cover or Pad) to choose an anchor
or set a focal point in percentages. Moving an anchored crop on the canvas
switches it to explicit offsets.

The worker caches up to 64 MiB of pixels and downloads for the current image. When you
edit or toggle a step, the next render resumes after the longest matching sequence of
steps. The least recently used results are evicted first. Replacing the image or leaving
the worker idle for a minute clears the cache.

## Source code

| Location | Description |
|---|---|
| [Editor](src/editor.rs) | Add and reorder pipeline steps. |
| [Model](src/model.rs) | Import, edit and export a pipeline. |
| [Worker](engine/src/lib.rs) | Render and encode images off the UI thread. |

## Acknowledgements

The [daisyUI components](https://github.com/sagikazarmark/dioxus-daisyui-components/tree/706c7a0916b7a6450cd90c059a7395a47672ddbc)
in `src/components` were installed with `dx components add button loading`.
The [sample photo](assets/alpine-lake.jfif) comes from
[Unsplash](https://images.unsplash.com/photo-1501785888041-af3ef285b470) under the
[Unsplash License](https://unsplash.com/license). Inter, Anton and Oswald are distributed under
the [SIL Open Font License](public/fonts-OFL.txt). This software is based in part on the work of the Independent JPEG Group.
