# Manual journal interchange v1

These files cover only the original journal table. Schema version 2 adds independent import, annotation, publication and study tables. See roasts.md. Back up the full SQLite file for recovery.

The Data page downloads all manual records. Treat these files as sensitive. Import by pasting the full UTF-8 export into an empty journal. Both formats round-trip the same data. Maximum encoded form request is 32 MiB. Use SQLite backups for large journals. Restore trusted data only. An import can republish previously released records.

JSON is an ordered array. Each entry has a consecutive integer id starting at 1, a string kind and a fields object mapping strings to strings. CSV has header id,kind,fields and one record per row with standard comma separation and double quote escaping. The fields column contains the JSON object. An illustrative shipment in both encodings follows.

    [{"id":1,"kind":"lot","fields":{"origin":"Example","grams":"1000"}}]

    id,kind,fields
    1,lot,"{""origin"":""Example"",""grams"":""1000""}"

Every child has a parent field containing an earlier ID as a decimal string. Top-level lot and restore forms may carry a placeholder parent of 0. Omit optional values or leave them empty. Dates use YYYY-MM-DD. Quantities in grams and elapsed seconds are whole numbers up to 10000000. Monetary values include the operator's currency in free text.

Kind | Parent | Required fields | Optional fields
---|---|---|---
lot | none | origin, grams | region, farm, producer, variety, process, elevation (m), harvest, purchase (date), supplier, price, supplier_notes, notes
roast | lot | date, equipment, charge, drop, yield | config, preheat, target, hypothesis, sensor, trace, yellow, first, second, storage, notes, failure, profile (profile ID)
use | roast | grams | reason
taste | roast | date, method, assessment | recipe, grind, water (°C), ratio, acidity, sweetness, body, bitterness, aroma, flavor, notes
review | roast | actual | good, bad, taste, next, failure
profile | roast | name | hypothesis
publish | roast | finding | excerpt, recipe
withdraw | roast | none | none

A trace is newline-separated elapsed seconds, optional measured °C and optional adjustment text separated by commas. Everything after the second comma belongs to the adjustment. Times increase strictly through drop. Include a measurement or adjustment on every line. Use the same temperature source when comparing traces. The operator records the source, no sensor equivalence is inferred. The five sensory intensity ratings are optional integers from 1 to 5.

Yellow, first, second and drop are elapsed seconds. Drying ends at yellowing. Development seconds equal drop minus first crack, with percentage calculated over total drop seconds. Weight loss is 100 × (charge − yield) / charge. Interval RoR is 60 × temperature change / elapsed seconds between measured points. No smoothing or missing sample estimation. A complete failure may yield zero grams. The newest publication decision wins. Brownouts list records with failure text.

SQLite schema version 1 is in migrations/001.sql. Every row stores its complete JSON entry. Transactions validate references and remaining balances before committing. No in-place edits, deletion or incremental merging in this edition. For corrections, retain a backup and validate a corrected full export in a separate empty database before switching.
