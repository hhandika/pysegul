import hashlib
import json
import pysegul
import pytest


def test_align_report(tmp_path):
    summary = pysegul.AlignmentSummary('nexus', 'dna', str(tmp_path), checksum='all')
    outputs = summary.from_dir('tests/align-data')
    report = pysegul.load_align_report(outputs['report'])
    assert report['datatype'] == 'dna'
    assert 'summary' in report

    envelope = pysegul.load_report(outputs['report'])
    assert envelope['schema_version'] == 3
    assert envelope['kind'] == 'align.summary'
    assert envelope['run']['frontend']['name'] == 'pysegul'
    assert envelope['run']['checksum_mode'] == 'all'
    assert len(envelope['inputs']['primary']) == 4
    assert all(entry.get('sha256') for entry in envelope['inputs']['primary'])
    assert all(entry.get('sha256') for entry in envelope['outputs']['files'])


def test_contig_report(tmp_path):
    summary = pysegul.ContigSummary('auto', str(tmp_path))
    outputs = summary.from_dir('tests/contig-data')
    report = pysegul.load_contig_report(outputs['report'])
    assert isinstance(report, dict)
    envelope = pysegul.load_report(outputs['report'])
    assert envelope['kind'] == 'contig.summary'


def test_distance_report(tmp_path):
    distance = pysegul.AlignmentDistance('nexus', 'dna', str(tmp_path))
    outputs = distance.from_dir('tests/align-data')
    report = pysegul.load_distance_report(outputs['report'])
    assert isinstance(report, dict)


def test_missing_report(tmp_path):
    with pytest.raises(ValueError):
        pysegul.load_align_report(str(tmp_path.joinpath('missing.json')))


def test_verify_and_tamper_detection(tmp_path):
    out_dir = tmp_path.joinpath('out')
    concat = pysegul.AlignmentConcatenation(
        'nexus',
        'dna',
        str(out_dir),
        'fasta',
        'raxml',
        output_prefix='merged',
        sort_sequence=True,
        checksum='all',
    )
    concat.from_dir('tests/align-data')
    assert concat.report_path is not None
    ok = pysegul.verify_report(concat.report_path)
    assert ok['passed'] is True
    assert ok['mismatched'] == 0

    merged_fas = out_dir.joinpath('merged.fas')
    merged_fas.write_text('>tampered\nAAAA\n')
    bad = pysegul.verify_report(concat.report_path, scope='outputs')
    assert bad['passed'] is False
    assert bad['mismatched'] >= 1


def test_replay_workflow_and_methods(tmp_path):
    step1_dir = tmp_path.joinpath('step1')
    concat = pysegul.AlignmentConcatenation(
        'nexus',
        'dna',
        str(step1_dir),
        'fasta',
        'nexus',
        output_prefix='joined',
        checksum='all',
    )
    concat.from_dir('tests/align-data')
    assert concat.report_path is not None

    step2_dir = tmp_path.joinpath('step2')
    summary = pysegul.AlignmentSummary('fasta', 'dna', str(step2_dir), checksum='all')
    out2 = summary.from_files([str(step1_dir.joinpath('joined.fas'))])

    step2_report = pysegul.load_report(out2['report'])
    assert len(step2_report['run']['parent_reports']) == 1

    wf_path = tmp_path.joinpath('segul-workflow.json')
    recipe = pysegul.export_workflow([out2['report']], str(wf_path), name='two-step')
    assert len(recipe['steps']) == 2

    replay_dir = tmp_path.joinpath('replayed')
    replayed_steps = pysegul.run_workflow(str(wf_path), str(replay_dir), checksum='all')
    assert len(replayed_steps) == 2

    single_replay_dir = tmp_path.joinpath('single_replay')
    replayed_single = pysegul.run_report(concat.report_path, str(single_replay_dir))
    assert replayed_single['kind'] == 'align.concat'

    methods_md = pysegul.export_methods(out2['report'], format='markdown', include_chain=True)
    assert 'SEGUL' in methods_md
    methods_txt_path = tmp_path.joinpath('methods.txt')
    methods_txt = pysegul.export_methods(
        out2['report'],
        format='text',
        include_chain=False,
        output_path=str(methods_txt_path),
    )
    assert methods_txt_path.exists()
    assert methods_txt == methods_txt_path.read_text()


def test_legacy_flat_report_compatibility(tmp_path):
    v2_dir = tmp_path.joinpath('v2')
    summary = pysegul.AlignmentSummary('nexus', 'dna', str(v2_dir))
    outputs = summary.from_dir('tests/align-data')
    envelope = pysegul.load_report(outputs['report'])

    legacy = tmp_path.joinpath('legacy_align-report.json')
    legacy.write_text(json.dumps(envelope['statistics']))
    loaded = pysegul.load_align_report(str(legacy))
    assert loaded['datatype'] == 'dna'
    assert 'summary' in loaded


@pytest.mark.parametrize(
    ('env_mode', 'options', 'expected'),
    [
        (None, {}, 'all'),
        ('none', {}, 'none'),
        (None, {'checksum': 'none'}, 'none'),
    ],
)
def test_default_checksum(tmp_path, monkeypatch, env_mode, options, expected):
    monkeypatch.delenv('SEGUL_CHECKSUM', raising=False)
    if env_mode:
        monkeypatch.setenv('SEGUL_CHECKSUM', env_mode)
    summary = pysegul.AlignmentSummary('nexus', 'dna', str(tmp_path), **options)
    summary.from_dir('tests/align-data')
    report = pysegul.load_report(summary.report_path)
    assert report['run']['checksum_mode'] == expected
    files = report['inputs']['primary'] + report['outputs']['files']
    assert all(bool(f.get('sha256')) == (expected == 'all') for f in files)


def test_draw_figure_from_report(tmp_path):
    # Composed in SEGUI. Typst source needs no fonts.
    source = 'tests/figure-data/figure_report.json'
    report = pysegul.run_report(source, str(tmp_path))
    assert report['kind'] == 'figure.compose'
    typst = tmp_path.joinpath('figure.typ')
    assert typst.read_text().count('Figure 1') >= 1
    copy = tmp_path.joinpath('figure_report.json')
    assert pysegul.verify_report(str(copy))['passed'] is True
    # Drawing the copy gives the same file.
    again = tmp_path.joinpath('again')
    pysegul.run_report(str(copy), str(again))
    assert again.joinpath('figure.typ').read_bytes() == typst.read_bytes()


def test_repeat_edits_with_the_original_file(tmp_path):
    # As saved over the file in the SEGUI alignment viewer.
    edited = tmp_path.joinpath('locus.fas')
    edited.write_text('>first\nACGA\n')
    original = tmp_path.joinpath('original.fas')
    original.write_text('>a\nACGT-A\n>b\nAC-TTA\n')
    convert = pysegul.AlignmentConversion('fasta', 'dna', str(tmp_path.joinpath('run')), 'nexus')
    convert.from_files([str(original)])
    report = pysegul.load_report(convert.report_path)
    source = report['inputs']['primary'][0]
    source['path'] = edited.name
    report['inputs']['base_dir'] = str(tmp_path)
    report['kind'] = 'align.edit'
    report['parameters'] = {
        'source': {
            'sha256': hashlib.sha256(original.read_bytes()).hexdigest(),
            'size_bytes': original.stat().st_size,
            'is_replaced': True,
        },
        'input_format': 'fasta',
        'datatype': 'dna',
        'output_format': 'fasta',
        'file_name': edited.name,
        'source_taxa': 2,
        'source_sites': 6,
        'taxa': [{'row': 1, 'name': 'a', 'new_name': 'first'}],
        'kept_sites': [[1, 3], [6, 6]],
    }
    report.pop('statistics', None)
    path = tmp_path.joinpath('locus_report.json')
    path.write_text(json.dumps(report))

    again = tmp_path.joinpath('again')
    with pytest.raises(Exception, match='Select the original file'):
        pysegul.run_report(str(path), str(again))
    repeated = pysegul.run_report(str(path), str(again), input=str(original))
    assert repeated['kind'] == 'align.edit'
    assert again.joinpath(edited.name).read_text() == edited.read_text()


@pytest.mark.parametrize(
    ('env_algorithm', 'options', 'expected'),
    [
        (None, {}, 'sha256'),
        (None, {'checksum_algorithm': 'sha256'}, 'sha256'),
        (None, {'checksum_algorithm': 'blake3'}, 'blake3'),
        ('blake3', {}, 'blake3'),
        ('blake3', {'checksum_algorithm': 'sha256'}, 'sha256'),
    ],
)
def test_checksum_algorithm(tmp_path, monkeypatch, env_algorithm, options, expected):
    monkeypatch.delenv('SEGUL_CHECKSUM', raising=False)
    monkeypatch.delenv('SEGUL_CHECKSUM_ALGORITHM', raising=False)
    if env_algorithm:
        monkeypatch.setenv('SEGUL_CHECKSUM_ALGORITHM', env_algorithm)
    summary = pysegul.AlignmentSummary('nexus', 'dna', str(tmp_path / 'run'), **options)
    summary.from_dir('tests/align-data')
    report = pysegul.load_report(summary.report_path)
    assert report['run']['checksum_algorithm'] == expected
    files = report['inputs']['primary'] + report['outputs']['files']
    other = {'sha256': 'blake3', 'blake3': 'sha256'}[expected]
    assert all(f.get(expected) and not f.get(other) for f in files)
    assert pysegul.verify_report(summary.report_path)['passed']

    # Reruns keep the algorithm of the report unless another is set.
    monkeypatch.delenv('SEGUL_CHECKSUM_ALGORITHM', raising=False)
    rerun = pysegul.run_report(summary.report_path, str(tmp_path / 'rerun'))
    assert rerun['run']['checksum_algorithm'] == expected
    rerun = pysegul.run_report(
        summary.report_path, str(tmp_path / 'other'), checksum_algorithm=other
    )
    assert rerun['run']['checksum_algorithm'] == other


def test_invalid_checksum_algorithm(tmp_path):
    with pytest.raises(ValueError, match='Invalid checksum algorithm'):
        pysegul.AlignmentSummary('nexus', 'dna', str(tmp_path), checksum_algorithm='md5')
