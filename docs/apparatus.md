# Apparatus register

The register lives at /equipment/. Each apparatus has a permanent directory URL. The Axum routes and static exporter enumerate the same registry and call the same HTML renderer. No database migration or client-side navigation is involved.

## Registering an apparatus

1. Add an entry to static/site/apparatus.json. Use a new stable designation in id and a permanent path such as equipment/example. Keep previous identifiers and URLs stable when the display name changes.
2. Supply name, aliases, class, operational status, label, specs as label/value pairs, and history as paragraphs. Keep the alias list specific to one apparatus. Matching ignores case and outer whitespace and otherwise requires equality. The ID and display name are automatic aliases. Check for collisions before publishing.
3. Optionally supply accent for an editorial observation, maintenance for dated maintenance or modification notes, and references for pairs of link text and HTTPS URLs. A photo accepts url, alt and caption. Use an approved, durable HTTPS location for a documentary image. Record authorship, permitted use and attribution, and identify a reference specimen in the caption. Omit unknown fields and unsupported claims.
4. Run make check and make snapshot. Inspect the new URL and the overview at phone and desktop widths in both themes. Verify the count, date range and source links against the released data. Commit the generated pages and their source together. See docs/operations.md for publication.

The registry, text and artwork references are public. Keep machine serial numbers, service credentials and file identifiers out of it. The JSON is embedded at build time with the other templates.

## Associating records

Imported records use the equipment field from the approved release snapshot. The notebook adapter admits only the two reviewed names. A ROEST release uses the source name. The register never searches raw hardware strings, capture metadata or private annotations. For a new adapter, project an approved public designation or registered alias into the released equipment field. If two units share a model, use their distinct designations. Names without an unambiguous match stay out of the register.

For a manual roast, open Preview and publish and choose Public apparatus. Leave it unlisted to withhold the association. Select the completed-roast checkbox only when the measurements should contribute. Entries with an anomaly can be linked as documents only. Earlier releases and bulk publications with no designation remain unlisted until explicitly updated. Withdrawing a publication removes the link and its statistical contributions on the next render and export.

## Reading the figures

The published count and dated range describe documents. A failed, incomplete or postponed entry remains accessible. Only notebook entries with a recorded stop can contribute measurements. That notation does not confirm success. Historical figures are provisional and use the normalized fields only. Missing and withheld values remain absent. Instrumented records need a positive elapsed duration. Explicitly approved manual measurements follow the same per-field rules.

Each row shows the number of usable observations over all associated publications. Green totals and medians use positive gram charges. Loss requires a valid weight pair. Duration and first crack are measured from charge. Development spans first crack to drop. Means of percentages are arithmetic means of individual ratios. Durations are rounded to the nearest second for display. An unsupported metric is omitted. A documented total does not estimate lifetime throughput.

## Visual decision log

Revision 6 of brand.toml records the apparatus application. All machines use the same rules, plate proportions and display type, with a compact secondary navigation row. The register uses the established dark and light site themes. No verified documentary photograph was available for this revision. The original HB mark and the existing TAN Dialogue webfont delivery remain unchanged.

For repeatable review run make snapshot, then python3 -m http.server 19789 --bind 127.0.0.1 --directory target/site. In another shell run the following for local screenshots. Stop the preview server after review.

    for page in equipment equipment/whirly-bird equipment/behmor equipment/roest; do
      for size in 390,844 1360,970; do
        chromium --headless --disable-gpu --window-size="$size" --virtual-time-budget=2000 \
          --screenshot="$PWD/target/${page##*/}-$size.png" "http://127.0.0.1:19789/$page/"
      done
    done

Inspect typography, legibility, link destinations and table overflow. Toggle the theme in the interactive preview and repeat after changing layout or content.
