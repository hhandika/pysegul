# PySEGUL

![Test](https://github.com/hhandika/pysegul/workflows/test/badge.svg)
[![PyPI version](https://badge.fury.io/py/pysegul.svg)](https://badge.fury.io/py/pysegul)
![PyPI - Downloads](https://img.shields.io/pypi/dm/pysegul)

Use PySEGUL to process alignments, sequences, reads, contigs, and MAF files in Python with [SEGUL](https://segul.app). See the [Python guides](https://www.segul.app/docs/api-usage/python/intro/) for examples and options.

> **Note:** PySEGUL v1.0.0 is not released yet. `pip` installs v0.5.0. Features marked v1.0.0 below will be available after the release.

## Install and check the version

```bash
python -m pip install pysegul
python -m pip show pysegul
```

PySEGUL v0.5.0 supports Python 3.9 or later. The upcoming **PySEGUL v1.0.0 and later** require Python 3.10 or later. See the [release notes](CHANGELOG.md) for compatibility changes.

## Summarize alignments

Put NEXUS alignments in `alignments` and choose a fresh output directory.

```python
import pysegul

summary = pysegul.AlignmentSummary(
    'nexus', 'dna', 'results', plot=pysegul.PlotOptions(format='svg')
)
outputs = summary.from_dir('alignments')
report = pysegul.load_align_report(outputs['report'])
print(outputs['locus'], outputs['plots'])
```

### Combined and per-locus results

**PySEGUL v1.0.0 or later** can write combined tables, individual taxon tables, and charts together. In v0.5.0, per-locus mode writes individual tables only, returns an empty dictionary, and cannot include charts.

```python
import pysegul

summary = pysegul.AlignmentSummary(
    'nexus', 'dna', 'details', per_locus=True,
    plot=pysegul.PlotOptions(format='svg'),
)
outputs = summary.from_dir('alignments')
print(outputs['per_locus_dir'], outputs['taxon'])
print(pysegul.verify_report(outputs['report'])['passed'])
```

Run reports record SHA-256 checksums of input and output files. Set `checksum='none'` to skip them, or `checksum_algorithm='blake3'` to use BLAKE3. `run_report` also draws figures exported from the SEGUI composer again from their report.

Version 1.0.0 also adds run reports, verification, reruns, workflow export, sequence sorting during concatenation, and read quality profiles. See [Charts and Reports](https://www.segul.app/docs/api-usage/python/plots_reports/) for the Python API.

## Find a task

The download and tree classes require **PySEGUL v1.0.0 or later**.

| SEGUL command               | PySEGUL class                                |
| --------------------------- | -------------------------------------------- |
| `segul align concat`        | `AlignmentConcatenation`                     |
| `segul align convert`       | `AlignmentConversion`                        |
| `segul align distance`      | `AlignmentDistance`                          |
| `segul align filter`        | `AlignmentFiltering`                         |
| `segul align split`         | `AlignmentSplitting`                         |
| `segul align summary`       | `AlignmentSummary`                           |
| `segul align trim`          | `AlignmentTrimming`                          |
| `segul align unalign`       | `AlignmentUnalignment`                       |
| `segul download assembly`   | `AssemblyDownload`                           |
| `segul download figshare`   | `FigshareDownload`                           |
| `segul download reads`      | `ReadDownload`                               |
| `segul download sequence`   | `SequenceDownload`                           |
| `segul download zenodo`     | `ZenodoDownload`                             |
| `segul partition convert`   | `PartitionConversion`                        |
| `segul read summary`        | `ReadSummary`                                |
| `segul contig summary`      | `ContigSummary`                              |
| `segul maf convert`         | `MafConversion`                              |
| `segul maf summary`         | `MafSummary`                                 |
| `segul sequence add`        | `SequenceAddition`                           |
| `segul sequence extract`    | `SequenceExtraction`                         |
| `segul sequence filter`     | `SequenceFiltering`                          |
| `segul sequence id`         | `IDExtraction`                               |
| `segul sequence remove`     | `SequenceRemoval`                            |
| `segul sequence rename`     | `SequenceRenaming`                           |
| `segul sequence translate`  | `SequenceTranslation`                        |
| `segul sequence transpose`  | `SequenceTranspose`                          |
| `segul tree collapse`       | `TreeCollapse`                               |
| `segul tree convert`        | `TreeConversion`                             |
| `segul tree distance`       | `TreeDistance`                               |
| `segul tree infer`          | `TreeInference`                              |
| `segul tree rename`         | `TreeRenaming`                               |
| `segul tree summary`        | `TreeSummary`                                |
| `--plot` and report viewers | `PlotOptions` and `load_*_report()`          |
