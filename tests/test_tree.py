import csv
from pathlib import Path

import pysegul
import pytest

TREES = 'tests/tree-data/bootstrap_unrooted.nwk'
SUPPORT = 'tests/tree-data/support.nwk'
SIMPLE = 'tests/tree-data/simple.nwk'


def read_tree(output_path):
    return next(output_path.glob('*.nwk')).read_text()


def write_alignments(path):
    path.mkdir()
    for name in ('gene_1', 'gene_2'):
        path.joinpath(f'{name}.fas').write_text(
            '>A\nACGTACGTACGTACGTAAAA\n>B\nACGTACGTACGTACGTAAAT\n'
            '>C\nACGTTCGTACGAACGTCCAT\n>D\nACGTTCGTACGAACGTCCAA\n'
            )
    return path


def test_tree_infer(tmp_path):
    alignments = write_alignments(tmp_path.joinpath('alignments'))
    infer = pysegul.TreeInference(
        'fasta', 'dna', str(tmp_path.joinpath('results')), model='k2p'
        )
    outputs = infer.from_dir(str(alignments))
    assert len(outputs['trees']) == 2
    assert all(Path(tree).exists() for tree in outputs['trees'])
    assert Path(outputs['summary']).exists()
    assert infer.report_path == outputs['report']


def test_tree_infer_parsimony_single_file(tmp_path):
    alignments = write_alignments(tmp_path.joinpath('alignments'))
    infer = pysegul.TreeInference(
        'fasta',
        'dna',
        str(tmp_path.joinpath('results')),
        method='mp',
        single_file=True,
        replicates=1,
        )
    outputs = infer.from_files(sorted(map(str, alignments.iterdir())))
    assert len(outputs['trees']) == 1


@pytest.mark.parametrize('options', [
    {'method': 'ml'},
    {'model': 'poisson'},
    {'replicates': 0},
    {'outgroup': ['A'], 'midpoint': True},
    ])
def test_tree_infer_invalid_options(tmp_path, options):
    with pytest.raises(ValueError):
        pysegul.TreeInference('nexus', 'dna', str(tmp_path), **options)


@pytest.mark.parametrize('method', ['mcc', 'mrc', 'mre', 'strict', 'map'])
def test_tree_summary(tmp_path, method):
    summary = pysegul.TreeSummary(
        'newick', str(tmp_path), method=method, rooted=False
        )
    outputs = summary.from_files([TREES])
    for name in ('tree', 'clades', 'topologies', 'report'):
        assert Path(outputs[name]).exists()


@pytest.mark.parametrize('burnin', [2, 0.2, '20%', '2'])
def test_tree_summary_burnin(tmp_path, burnin):
    summary = pysegul.TreeSummary('newick', str(tmp_path), burnin=burnin)
    outputs = summary.from_files([TREES])
    with open(outputs['topologies'], newline='') as file:
        assert sum(int(row['count']) for row in csv.DictReader(file)) == 8


def test_tree_summary_invalid_burnin(tmp_path):
    with pytest.raises(ValueError):
        pysegul.TreeSummary('newick', str(tmp_path), burnin='120%')


def test_tree_distance(tmp_path):
    distance = pysegul.TreeDistance(
        'newick', str(tmp_path), metric='rf,kf', rooted=False, long_format=True
        )
    outputs = distance.from_files([TREES])
    assert sorted(outputs['matrices']) == ['kf', 'rf']
    with open(outputs['matrices']['rf'], newline='') as file:
        rows = list(csv.reader(file))
    assert len(rows) == 11
    # The first five trees are the same.
    assert [float(value) for value in rows[1][1:6]] == [0.0] * 5
    assert float(rows[1][7]) > 0
    assert Path(outputs['pairwise_long']).exists()
    assert outputs['target'] is None
    assert outputs['plots'] == []


def test_tree_distance_target_and_plot(tmp_path):
    # The first tree of the target file is used.
    distance = pysegul.TreeDistance(
        'newick', str(tmp_path), target=TREES, plot=pysegul.PlotOptions(format='typst')
        )
    outputs = distance.from_files([TREES])
    assert Path(outputs['target']).exists()
    assert outputs['matrices'] == {}
    assert outputs['plots']


@pytest.mark.parametrize('options', [
    {'metric': 'quartet'},
    {'thin': 2, 'sample': 2},
    {'thin': 0},
    {'target': TREES, 'against': TREES},
    {'against': 'tests/missing.nwk'},
    ])
def test_tree_distance_invalid_options(tmp_path, options):
    with pytest.raises(ValueError):
        pysegul.TreeDistance('newick', str(tmp_path), **options)


def test_tree_convert(tmp_path):
    convert = pysegul.TreeConversion('auto', str(tmp_path), 'nexus')
    convert.from_dir('tests/tree-data')
    trees = [path for path in tmp_path.iterdir() if path.suffix != '.json']
    assert len(trees) == 3
    assert all('#NEXUS' in path.read_text() for path in trees)
    assert Path(convert.report_path).exists()


def test_tree_collapse(tmp_path):
    collapse = pysegul.TreeCollapse('newick', str(tmp_path), 90)
    collapse.from_files([SUPPORT])
    # UFboot below 90 is collapsed: (E,F) and (C,D,E,F).
    assert read_tree(tmp_path).count('(') == Path(SUPPORT).read_text().count('(') - 2


def test_tree_collapse_invalid_cutoff(tmp_path):
    with pytest.raises(ValueError):
        pysegul.TreeCollapse('newick', str(tmp_path), -1)


def test_tree_rename_from_file(tmp_path):
    rename = pysegul.TreeRenaming('newick', str(tmp_path))
    rename.input_files = [SIMPLE]
    assert rename.replace_id_from_file('tests/tree-data/names.csv') is None
    tree = read_tree(tmp_path)
    assert 'Rattus_rattus' in tree
    assert 'Taxon_A' not in tree


def test_tree_rename_dry_run(tmp_path):
    rename = pysegul.TreeRenaming('newick', str(tmp_path), dry_run=True)
    rename.input_files = [SIMPLE]
    names = rename.replace_string('Taxon_', 'T')
    assert ('Taxon_A', 'TA') in names
    assert len(names) == 5
    assert list(tmp_path.iterdir()) == []


def test_tree_missing_input(tmp_path):
    with pytest.raises(ValueError):
        pysegul.TreeConversion('newick', str(tmp_path)).from_dir('tests/id-data')


def test_tree_report_can_be_rerun(tmp_path):
    summary = pysegul.TreeSummary('newick', str(tmp_path.joinpath('first')))
    outputs = summary.from_files([TREES])
    pysegul.run_report(outputs['report'], str(tmp_path.joinpath('second')))
    first = Path(outputs['tree'])
    assert tmp_path.joinpath('second', first.name).read_text() == first.read_text()
