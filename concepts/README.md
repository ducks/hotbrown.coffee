# Hot Brown · visual review

Run from the project root with Python 3.

    python3 -m http.server 8790 --bind 127.0.0.1 --directory concepts

Open http://127.0.0.1:8790/ and select a homepage. The page footers link back here. These studies have no database connection and assume an empty archive. Roast, Rest and Taste change an explanatory diagram only. No plotted sample data or invented reports.

## Decision log

Revision 1 of the application identity remains in place. The owner requested a stronger industrial identity, an off-white field and a larger Dialogue wordmark. Three new drafts await review. No selection has been made. Their individual layouts and artwork are independent of the app. The common mark combines a support, a flame with a seed cut and a burner base. It is an exploratory favicon, separate from the production mark. Recolor both paths with one ink for a single-color proof.

The catalog study pairs a stacked name with an orange plate. The publication study sets the name horizontally, with an editorial column and a seed engraving. The instrument study gives the visitor a manual selector. The first tests the impact of a technical poster, the second prioritizes long reading, and the third prioritizes interaction.

## Files and type

The original illustrations are editable SVG, including an inline dial in instrument/index.html. They are schematic identity work. No claim of botanical or instrument calibration accuracy. The supplied TAN-DIALOGUE.zip provides the two local Dialogue Prologue WOFF2 files. Place copies under concepts/fonts as regular.woff2 and italic.woff2, using the same files as the journal. Exclude these proprietary files from source and deployment. Font metadata identifies the regular TTF as TAN - DIALOGUE PROLOGUE Regular. Browser proofing uses the corresponding webfont pair. No TTF is required. Body text and technical labels use system sans and monospace families.

With the local server running, python3 tests/concepts.py uses Chromium, chromedriver and ImageMagick to capture the three desktop previews and mobile proofs, inspect font status and exercise the process control. Regenerate the previews after changes. The draft layouts live in page.css in each directory. Choosing a direction precedes any changes to the application design specification or shared production styles.
