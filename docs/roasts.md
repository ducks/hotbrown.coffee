# Roast register and import guide

## Operator workflow

Open http://127.0.0.1:8787/journal/ on the trusted local machine. Log in for the full journal. Visitors see only released snapshots.

1. Open Import. Pick a server-configured local archive or ROEST Connect, enter a machine and filter by batch, comma list, inclusive range or inclusive UTC dates. Preview reads summaries. Check only your batches. Already imported IDs are labeled. The server repeats the scoped lookup before fetching checked records. A failed selection writes no captures.
2. Journal lists imported and manual records. Open Batch weights to enter several final weights together. A placeholder shows the underlying reading when there is no override. Both masses share one unit. Confirm it before recording corrections. Choosing another unit relabels the numbers and does not convert them. Clear an override to return to the source. Blank final mass leaves loss unknown.
3. Open a record to edit coffee, observations, hypothesis or observed turning point, and add dated tasting entries. Manual inventory and tasting workflows remain accessible through Original journal entry. Imported records do not debit inventory automatically because machine data does not identify a private lot.
4. Experiments holds private collections. Save a question, controls and variations with any subset of the register. A roast can belong to multiple collections or none. Edit the same experiment to add tastings and conclusions.
5. Select 2–12 records in Journal. Compare at charge, first crack or drop. Tables retain all selections. Curves without the selected event are explicitly excluded. Selected channels overlay a single time axis. Each channel and unit pair shares one vertical scale across batches. The first two scales use the left and right axes. Further scales show their bottom and top limits in the legend. Compare heights only within a scale. Use the pointer or keyboard slider to inspect exact measured samples. The inspector marks the nearest sample if times differ and shows every reading at a repeated offset. On phones use Full view for all channels and columns.
6. Select individual cards or use Select all for the filtered journal. Changing a filter clears hidden selections. Choose Make public or Make private, review the affected list and confirm. Existing public snapshots are skipped when making records public. Withdrawal removes the report from the live app. Rebuild and replace static deployments separately.
7. Release a public snapshot on an imported record only after reviewing the listed fields. Coffee name and supplier appear in released records. Purchase prices and private notes stay private. Public findings, profile names and tasting excerpts are optional. Changing a private annotation leaves the snapshot unchanged. Publish again to update or withdraw to revoke. Manual entries retain their existing publication flow.

## CLI and settings

The default feature links roest-rs version 20261217.0.0. Run make setup first. The client target verifies and unpacks the source-only crate inside vendor. This snapshot includes the upstream licenses and a short replacement README with no local machine identifiers. The standalone checkout can evolve independently. Cargo.lock pins transitive dependencies. The client and Hot Brown use compatible bundled SQLite. The client adapter is optional at compile time. After setup, cargo build --locked --no-default-features omits the ROEST network client and command interface. The journal, stored measurements and publication routes still work.

Set DB_PATH to an absolute path when scripting against the same file as a service. Use a restrictive umask. ROEST_ARCHIVE is the directory containing manifest.json from roest export. The archive is never uploaded from the browser. The CLI accepts --archive PATH or --live. Live access uses roest_rs::api::Api::from_env. Set ROEST_TOKEN_FILE on the server to a private, owner-only token file. The library also accepts ROEST_TOKEN. Keep it out of logs, arguments and source. ROEST_MACHINE defaults the form only. ROEST_MAX_PAGES limits live listing traversal (30 by default). An incomplete listing fails closed. Only explicitly selected detail and point endpoints are requested.

    umask 077
    export DB_PATH="$PWD/hotbrown.sqlite"
    export ROEST_ARCHIVE="$HOME/roest-archive"
    export ROEST_MACHINE=7  # replace with your machine ID
    make preview ARGS="--machine $ROEST_MACHINE --since 2026-12-17 --until 2026-12-17"
    make import ARGS="--machine $ROEST_MACHINE --batches 41-50 --since 2026-12-17 --until 2026-12-17 --confirm-unit-g"
    target/debug/hotbrown import --machine $ROEST_MACHINE --id 12345
    target/debug/hotbrown import --machine $ROEST_MACHINE --batches 41,43-45
    make verify-capture

The last command is an optional local audit for the original ten December 17 records. The standard test gate uses synthetic archives, requires no credentials and never calls the live service. Dates filter by UTC start. Date-only CLI selection is preview-only for shared machines. Pass explicit batch numbers or a log ID after review. --confirm-unit-g confirms grams for new rows only. Replays do not update existing rows. An ID conflict with a different machine or batch fails. Upstream corrections are not silently synchronized.

## Data contract

SQLite version 2 preserves the append-only manual journal. A record key mN refers to a manual journal entry, rN to an immutable import. The comparison projection is shared. The UI can read existing records without an upstream connection.

* captures stores a unique (source, external_id), machine ID, batch, time, profile, neutral record JSON and two original response bodies as BLOBs. A manifest checksum detects an incomplete or changed local file. Trust the origin of an archive independently.
* Record separates metadata, coffee, events, units and ordered samples. The sample array index is sequence. Each point has optional elapsed milliseconds and a map of numeric channel values. Missing keys are absent observations. Duplicate times stay in the source order. Vendor-specific nested metadata, nonnumeric values, raw event codes and original nulls remain in the private originals.
* annotations and tastings store operator data separately. studies and members represent many-to-many private experiments. releases stores an explicit snapshot for each released import. No study or private tasting table is served publicly.
* Extend the application with another adapter that supplies Capture and Record. Only the ROEST adapter interprets ROEST response fields. Manual readings use their original Celsius scale. Other device integrations are future work.

Charge is the source start reference. Dry end labels yellowing, and explicit first crack takes priority over its recorded offset. Drop is never synthesized from the end of a log. Development is drop minus first crack divided by roast duration for the ratio. Drying and browning require their boundary events. Missing or reversed intervals are unknown. Min* denotes a turning point estimate only when the minimum measured bean value between charge and dry end has higher readings on both sides. A supplied operator time replaces that estimate. RoR is derived from consecutive bean readings, scaled to one minute without smoothing. Nonpositive intervals give no value. Connecting lines are a visual aid. Unknown sensor units remain labeled source. Drum speed uses rpm. Fan settings are not measured airflow.

## Archive and recovery

For public hosting use make static or PUBLIC_ONLY=1 as described in operations.md. Set ARCHIVE_URL only for a live deployment supporting shareable comparisons.

Public paths are /roasts, /roasts/{key}, /roasts/{key}/data.json and /roasts/{key}/data.csv. Comparison links take the form /overlay?pick_r1=1&pick_r2=1&align=first. Every selected key must be published at request time. A withdrawn record invalidates the whole shared comparison. Downloads preserve the released raw numeric measurements and sequence, plus derived RoR. JSON also contains event offsets, coffee and public prose. CSV starts with sequence and elapsed_ms. Import snapshots omit machine and batch identifiers, vendor payloads, private comments, unreviewed profile names and arbitrary unknown channels. The byte-exact vendor responses are only on the private metadata and points endpoints. Exercise care with spreadsheet formula evaluation.

Use SQLite backup and restore as described in operations.md. Legacy manual JSON and CSV are not full database backups. Always retain raw source archives separately. A rollback to 0.1.0 requires its pre-migration backup. Rehearse a restore on private ports before exposing the archive. Public material contained in a restored backup can include previously withdrawn records.

## Historical notebook transport v1

Keep the transport and photographs outside the repository. Use the same DB_PATH as the journal and take a SQLite backup as described in docs/operations.md. With FILE pointing at a local JSON file, run each step separately.

    export FILE="$HOME/Downloads/hotbrown-historical-captures.json"
    make historical ARGS="validate \"$FILE\""
    make historical ARGS="preview \"$FILE\""
    make historical ARGS="import \"$FILE\""
    make historical ARGS="preview \"$FILE\""

Validation does not open the database. Preview opens an existing v2 journal read-only and shows each identifier, date, apparatus, coffee, completeness, verification and duplicate state. Import saves the entire file privately in one transaction, including initial notes. The same source and external ID are immutable. Exact replays preserve owner edits. A conflicting transcription aborts the batch. Resolve conflicts against the original notebook before proceeding. The adapter does not write inventory or fabricate sensor readings. To run without ROEST, use make client, cargo build --locked --no-default-features, then target/debug/hotbrown historical preview "$FILE" or another action.

Review the normalized fields in the local Journal. Select entries there for individual release, or issue the following command **only for a file whose entire contents are approved**.

    make historical ARGS="publish \"$FILE\""
    make snapshot

Publish checks every imported capture against the file, skips existing releases and atomically snapshots the remaining entries. It also re-releases previously withdrawn entries in that file. Use a smaller transport with an updated count for a subset. Review public/ before committing. Pages publishes the reviewed snapshot on main. The filter at /journal/#historical works in the exported site and in the live app.

### Preparing additional pages

Use a UTF-8 JSON object with format `hotbrown-historical-capture-transport-v1`, integer count and nonempty captures array. No fixed batch size, page number or date range is required. Each capture contains the following fields.

- external is a unique stable string matching metadata.id. Never reuse an ID for a different page.
- machine and record.equipment must match metadata.equipment and be Behmor or Whirly Bird. Set record.source to Historical notebook.
- record uses the Record structure in src/records.rs. Use YYYY-MM-DD for started, matching metadata.date, or null for unknown. Keep local clock notation and uncertain readings in metadata. Use null batch, empty units and events objects when absent, and empty arrays for record.samples and capture points.
- Only put reviewed, public-safe origin, name, process, variety and producer labels in record.coffee. Omit unknown labels. The profile and all original settings remain private.
- Use green and roasted in grams with weight_unit g, or null for missing weights. Each retained value must match metadata.green_weight_g or metadata.roasted_weight_g. Only include plausible elapsed offsets in events. Use charge 0 as a reference, then first, second or drop in increasing milliseconds corresponding to metadata.timing.first_crack_start_s, second_crack_start_s and roast_end_s. An empty events object is valid.
- metadata contains the original archival entry, including settings, uncertainties and source references. Use status stop_recorded, failed, incomplete or postponed, verification_status needs_review or transcribed_unverified, and equipment_basis explicit or inferred_from_notation_and_notebook_context. The public notebook object contains only these three enumerated fields.
- private_annotations may contain notes and hypothesis. publication_hint must include matching status, boolean review_required and withheld_record_fields. Withheld measurements must be absent or null in the normalized record. Advisory prose is never automatically published.

Only a stop_recorded entry can have provisional calculations. A stop does not establish success. Development requires both first and drop, the ratio also needs a positive elapsed duration, and loss requires both weights. Unverified offsets have no timezone and do not support sensor plots. Incomplete, postponed and failed documents retain available readings without analytical totals. See tests/historical.py for a synthetic transport.
