import pysegul
import pytest

from os import listdir

def test_read_summary(tmp_path):
    input_dir = 'tests/raw-data'
    input_format = 'auto'
    for summary_mode in ('basic', 'default'):
        output_path = tmp_path.joinpath(f'results_{summary_mode}')
        summary = pysegul.ReadSummary(
            input_format,
            summary_mode,
            str(output_path),
            'read_summary',
        )
        outputs = summary.from_dir(input_dir)
        assert output_path.exists()
        assert outputs['summary'].endswith('read_summary_read-summary.csv')
        results = listdir(output_path)
        assert 'read_summary_report.json' in results
        assert len([f for f in results if not f.endswith('report.json')]) == 1

def test_read_summary_complete(tmp_path):
    output_path = tmp_path.joinpath('results')
    summary = pysegul.ReadSummary(
        'auto',
        'complete',
        str(output_path),
        'read_summary',
        phred='33',
        dup_sketch_size=1000,
        qc_profile='amplicon',
        )
    outputs = summary.from_dir('tests/raw-data')
    assert outputs['report'] is not None
    report = pysegul.load_read_report(outputs['report'])
    assert report['qc_profile'] == 'amplicon'
    assert len(report['samples']) == 4
    sample = report['samples'][0]
    assert sample['qc_status'] in ('Pass', 'Warn', 'Fail')
    assert sample['qc_profile'] == 'amplicon'
    assert sample['qc'][0]['name'] == 'Q30 bases'
    assert 'effective_mean_qscore' in sample['metrics']
    assert 'mean_complexity' in sample['metrics']
    assert len(report['pairs']) == 2
    assert report['pairs'][0]['in_sync'] is True
    assert report['pairs'][0]['qc_status'] == 'Pass'
    assert report['cohort'] is not None
    assert report['cohort']['sample_count'] == 4


def test_read_summary_invalid_options(tmp_path):
    with pytest.raises(ValueError):
        pysegul.ReadSummary('auto', 'basic', str(tmp_path), phred='50')
    with pytest.raises(ValueError):
        pysegul.ReadSummary('auto', 'complete', str(tmp_path), qc_profile='invalid')
