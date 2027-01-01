import json

import pysegul
import pytest

from os import listdir


def test_align_trim(tmp_path):
    input_dir = 'tests/align-data'
    input_format = 'nexus'
    datatype = 'dna'
    output_format = 'fasta'
    output_path = tmp_path.joinpath('results')
    trim = pysegul.AlignmentTrimming(
        input_format,
        datatype,
        str(output_path),
        output_format,
        )
    trim.input_dir = input_dir
    trim.missing_data(0.5)
    assert output_path.joinpath('trimming_summary.csv').exists()
    results = listdir(output_path.joinpath('trimmed_alignments'))
    assert len(results) == 4


def trimming(tmp_path):
    trim = pysegul.AlignmentTrimming(
        'nexus', 'dna', str(tmp_path.joinpath('results')), 'fasta')
    trim.input_dir = 'tests/align-data'
    return trim


def test_trim_combined(tmp_path):
    trim = trimming(tmp_path)
    trim.trim(max_missing=0.5, remove_singletons=True, save_removed=True)
    with open(trim.report_path) as file:
        report = json.load(file)
    kinds = [c['kind'] for c in report['parameters']['criteria']]
    assert kinds == ['missing_data', 'singletons']
    assert tmp_path.joinpath('results', 'removed_sites.csv').exists()


def test_trim_matches_missing_data(tmp_path):
    first = trimming(tmp_path.joinpath('a'))
    first.missing_data(0.5)
    second = trimming(tmp_path.joinpath('b'))
    second.trim(max_missing=0.5)
    files = [tmp_path.joinpath(d, 'results', 'trimming_summary.csv')
             for d in ('a', 'b')]
    assert files[0].read_text() == files[1].read_text()


def test_trim_needs_criterion(tmp_path):
    with pytest.raises(Exception):
        trimming(tmp_path).trim()
