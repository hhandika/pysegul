import pysegul

from csv import DictReader
from os import listdir

def test_contig_summary(tmp_path):
    input_dir = 'tests/contig-data'
    input_format = 'auto'
    prefix = 'contig_summary'
    output_path = tmp_path.joinpath('results')
    output_dir = str(output_path)
    summary = pysegul.ContigSummary(
        input_format,  
        output_dir,
        prefix
        )
    summary.from_dir(input_dir)
    assert output_path.exists()
    # Check if the output directory contains the expected files
    results = listdir(output_path)
    assert len(results) == 2


def test_contig_min_length(tmp_path):
    def rows(name, **options):
        summary = pysegul.ContigSummary('auto', str(tmp_path / name), **options)
        files = summary.from_dir('tests/contig-data')
        with open(files['summary'], newline='') as table:
            return list(DictReader(table))

    full = rows('full')
    longest = max(int(row['max']) for row in full)
    kept = rows('kept', min_length=longest)
    assert all(int(row['excluded']) == 0 for row in full)
    assert all(int(row['L50']) >= 1 for row in full)
    assert sum(int(row['contig_count']) for row in kept) >= 1
    for before, after in zip(full, kept):
        total = int(after['contig_count']) + int(after['excluded'])
        assert total == int(before['contig_count'])
