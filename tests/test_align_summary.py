from pathlib import Path

import pytest

import pysegul


def test_align_summary(tmp_path):
    summary = pysegul.AlignmentSummary(
        'nexus', 'dna', str(tmp_path), output_prefix='combined'
    )
    outputs = summary.from_dir(str(Path('tests', 'align-data')))
    assert outputs['per_locus_dir'] is None
    assert outputs['plots'] == []
    assert len(list(tmp_path.iterdir())) == 4
    assert summary.report_path == outputs['report']


def test_align_summary_per_locus(tmp_path):
    summary = pysegul.AlignmentSummary(
        'nexus', 'dna', str(tmp_path), output_prefix='combined',
        per_locus=True, checksum='all',
    )
    inputs = sorted(Path('tests', 'align-data').glob('*.nex*'))
    outputs = summary.from_files([str(path) for path in inputs])
    tables = Path(outputs['per_locus_dir'])
    assert tables == tmp_path / 'per_locus'
    assert len(list(tables.glob('*.csv'))) == len(inputs)
    assert outputs['plots'] == []
    for key in ('locus', 'taxon', 'text', 'report'):
        assert Path(outputs[key]).is_file()
    assert summary.report_path == outputs['report']
    report = pysegul.load_align_report(summary.report_path)
    assert len(report['per_locus']) == len(inputs) == report['summary']['loci']
    assert pysegul.verify_report(summary.report_path)['passed']


@pytest.mark.parametrize('per_locus', [False, True])
def test_align_summary_preserves_existing_files(tmp_path, per_locus):
    summary = pysegul.AlignmentSummary('nexus', 'dna', str(tmp_path), per_locus=per_locus)
    outputs = summary.from_dir(str(Path('tests', 'align-data')))
    table = Path(outputs['taxon'])
    table.write_text('keep this file')
    with pytest.raises(ValueError):
        summary.from_dir(str(Path('tests', 'align-data')))
    assert table.read_text() == 'keep this file'
