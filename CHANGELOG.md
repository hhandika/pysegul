# Release Notes

## v1.0.0 (Unreleased)

### New Features

- Export a tree or an alignment's character counts with `PlotOptions.export_tree` and `PlotOptions.export_characters`, including editable Typst source.
- Phylogenetic tree inference, summary trees, tree distances, format conversion, tip renaming, and weak-branch collapsing.
- Write combined alignment summaries, per-locus taxon tables, and optional charts in one run.
- Reproducible JSON reports across all tasks with checksums of input and output files, plus helpers to verify, rerun, and export workflows and Methods text.
- SHA-256 checksums by default, or BLAKE3 with `checksum_algorithm`.
- Download reads, genome assemblies, and sequences from GenBank and ENA by accession.
- Download published datasets from Zenodo and Figshare.
- Reports for downloads, which can be verified and repeated.
- Sequence sorting option for alignment concatenation.
- More alignment trimming methods, which can be combined.
- Draw figures exported from the SEGUI composer again from their report with `run_report`.
- Rerun figures, and edits to alignments and trees, saved from the SEGUI viewers. Set the original file with `input`.
- Typst charts, PNG resolution (`dpi`), and archival PDF (`archival`) in `PlotOptions`.
- Expanded read summary quality metrics, paired-end and cohort summaries, and technology-specific quality profiles.
- L50, L90, auN, length quartiles, and N per 100 kb in contig summaries, and a minimum contig length with `min_length`.
- Prebuilt wheels for Windows ARM64 and all supported Python versions on Windows and macOS.

### Improvements

- Faster pairwise distances from DNA alignments.
- More accurate duplicate read percentages in read summaries.
- Steadier run times for read summaries of several files.

### Breaking Changes

- Trimming by missing data keeps sites exactly at the threshold.
- Alignments with no sites left after trimming are no longer written.
- With `per_locus=True`, `AlignmentSummary` returns output paths instead of an empty dictionary. 
- Individual tables move into `per_locus/`. The new `per_locus_dir` key is `None` when disabled.
- Require Python 3.10 or later.
- Rename the previous default read summary mode to basic (keeping `default` as an alias).
- Charts look different, as they are now drawn like figures in SEGUI. PNG charts are 300 dpi, and SVG charts need a font.

## v0.5.0 - 2026-11-16

### New Features

- Compute pairwise genetic distances with optional group mean distances.
- Alignment trimming, unaligning, expanded alignment filtering, and per-locus alignment summaries.
- MAF conversion and summary statistics.
- Sequence addition, filtering, transposition, renaming (with dry-run), and extraction from an ID file.
- Export PNG, SVG, and PDF charts from summary and distance tasks, and load JSON summary reports as Python dictionaries.

### Improvements

- Ship type stubs and docstrings for editor autocomplete and inline help.
- Align default options with the SEGUL CLI and return output paths and counts from summary, distance, and MAF conversion tasks.
- Add quality-offset and duplication-sketch options to read summaries.
- Publish full Python API documentation on the SEGUL website.

### Bug Fixes

- Fix inverted partition-checking behavior when splitting alignments and converting partitions.
- Fix unique sequence ID files being written twice when mapping IDs.

### Breaking Changes

- Require Python 3.9 or later.
- Raise `ValueError` instead of panic errors on invalid options and summary errors.
- Require output prefix and partition format at initialization when concatenating filtered alignments.
- Remove internal helper methods in favor of the standard `from_files()` and `from_dir()` entry points.

## v0.4.1 - 2024-06-27

- Fix CI issues.

## v0.4.0 - 2024-06-27

- Add sequence features.

## v0.3.0 - 2024-06-20

- Add utility module.

## v0.2.1 - 2024-06-19

- Fix concatenated output files missing file extensions.

## v0.2.0 - 2024-06-19

- Add alignment and genomic features.

## v0.1.0 - 2024-06-19

- Initial release with alignment concatenation.
