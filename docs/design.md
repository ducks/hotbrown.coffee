# Hot Brown · first edition

## Product specification

A home roaster starts with a bag, a question and a scale. The private bench opens on the experiment register. Receive a lot once, weigh a charge against available stock, and transcribe the roast from a notebook. Leave unobserved temperatures and milestones blank. Save even a complete loss. Review the trace, deduct coffee used, cup it on several days, then compare the outcome with the original hypothesis. The next experiment can start from a named reference.

Only a deliberate release puts a report in the visitor archive. Show the operator the exact report before release. A visitor should understand the method, how much evidence exists and what remains uncertain. Support withdrawal. No invented results, sample data or automatic sensor claims in production.

Acceptance walk through | Expected evidence
---|---
Receive 1000 g and charge 200 g | 800 g remains even after restart
Drop 170 g at 600 s with first crack at 480 s | 15% loss, 120 s development, 20% ratio
Omit temperatures | No curve or implied measurements
Taste on day three and write a retrospective | Both belong to the original batch
Release, then withdraw | Public record appears then disappears, private fields never appear

## Architecture

One Rust process serves the publication router and a loopback-only /journal router on one port. Public-only mode omits /journal entirely. A static build renders the public pages from one read-only SQLite snapshot. Reject browser writes from foreign origins. SQLite is the authority. Serialize short transactions and render snapshots on blocking workers. Ordinary HTML forms work independently of HTMX, which enhances navigation. Local JavaScript adds chart inspection and entry aids. No CDN or external data service.

## Data model

Use an append-only journal of typed records with monotonic integer keys. A shipment owns its provenance and received grams. An experiment references one shipment and records dated inputs, elapsed seconds, optional observations and yield. It is also the brown batch. Derive both balances from charges, yields and usage. Tastings, retrospectives, profiles, withdrawals of coffee and publication decisions reference experiments. A profile is a named reference to immutable settings. Publication is a reversible selection with separately authored public prose. Validate references and quantities in order on write and replay on import. Trade linear reads for a small, auditable home journal.

## Implementation plan

1. Establish configuration, schema and transactional append with validation. Prove inventory and derived metrics.
2. Build the register, shipment and roast forms, batch dossier and plot. Exercise missing observations.
3. Add tasting, usage and review, then a narrow publication projection. Test withdrawal and leakage.
4. Add comparison, reference runs, failure index and portable interchange. Verify the whole loop in an isolated database.
5. Package, rehearse recovery and document operating boundaries.

## Visual direction

Use a dark instrument fascia above a warm paper record. Set the name in heavy tightly spaced display type beside an editable suspended-bean burner mark. Orange identifies active instruments and stamped actions. Ruled grids, tabular measurements, oversized titles and small typed accession labels carry the hierarchy. On narrow screens, stack the record in reading order. Keep quantities and units together. The archive introduces the experiment before the data. The bench prioritizes writing and finding records.

## Roadmap

Next, add correction entries, more flexible journal merging and field trials with other home roasters. Explore Artisan imports and compatible hardware only after documenting clock and sensor provenance. Consider live dashboards separately from manual transcription. Investigate statistical associations with tasting results once there are repeated comparable trials. Keep optional local LLM retrospectives separate from evidence. Later consider community sharing, Bean Ledger integration, printable reports and bag labels, and declarative version-controlled profiles.

## Second edition · imported measurements

The machine-independent projection and two data paths are described in roasts.md. A manual inventory entry remains a journal event. Importing machine measurements never constructs a fictional inventory transaction. Shared plots and comparisons consume the neutral Record representation. A separate read-only projection protects the shared machine's private metadata on the archive listener. Experiment collections sit above individual batches. Next adapter work can reuse the same record contract and publication tests.
