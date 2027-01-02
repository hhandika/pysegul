import pysegul
import pytest

from pathlib import Path

# Typst source needs no fonts, so these run on any machine.
TYPST = pysegul.PlotOptions(format='typst')


def assert_plots(outputs):
    assert len(outputs['plots']) > 0
    for path in outputs['plots']:
        assert Path(path).exists()
        assert path.endswith('.typ')


def test_align_summary_plot(tmp_path):
    summary = pysegul.AlignmentSummary('nexus', 'dna', str(tmp_path), plot=TYPST)
    outputs = summary.from_dir('tests/align-data')
    assert_plots(outputs)
    assert Path(outputs['plots'][0]).parent == tmp_path.joinpath('plots')


def test_export_tree(tmp_path):
    tree = tmp_path / 'tree.nwk'
    tree.write_text('((sample_A:1,B:2):1,C:3);')
    out = tmp_path / 'figures' / 'tree.typ'
    TYPST.export_tree(tree, out, labels={'sample_A': 'A'})
    source = out.read_text(encoding='utf-8')
    assert '#let segul-tree() = block(width: 240.94pt' in source
    assert '"A"' in source and '"B"' in source and 'sample_A' not in source
    assert 'sample_A' in tree.read_text()
    with pytest.raises(FileExistsError):
        TYPST.export_tree(tree, out)
    assert out.read_text(encoding='utf-8') == source


def test_export_characters(tmp_path):
    data = tmp_path / 'alignment.fas'
    data.write_text('>one\nA-G?\n>two\nACGT\n')
    summary = pysegul.AlignmentSummary('fasta', 'dna', str(tmp_path))
    outputs = summary.from_files([str(data)])
    out = tmp_path / 'characters.typ'
    TYPST.export_characters(outputs['report'], out, width_mm=120)
    source = out.read_text(encoding='utf-8')
    assert '#let segul-chart()' in source and 'width: 340.16pt' in source
    assert '- (gap)' in source and '? (missing)' in source
    assert '"Characters"' in source and '"T"' in source


@pytest.mark.parametrize('format', ['png', 'svg', 'pdf'])
def test_standalone_figures(tmp_path, format):
    plot = pysegul.PlotOptions(format=format)
    tree = tmp_path / 'tree.nwk'
    tree.write_text('((A,B),C);')
    summary = pysegul.AlignmentSummary('nexus', 'dna', str(tmp_path))
    outputs = summary.from_dir('tests/align-data')
    a = tmp_path / f'tree.{format}'
    b = tmp_path / f'characters.{format}'
    try:
        plot.export_tree(tree, a)
        plot.export_characters(outputs['report'], b)
    except ValueError as error:
        if 'No fonts' not in str(error):
            raise
        pytest.skip('No fonts installed')
    assert a.stat().st_size > 0 and b.stat().st_size > 0


@pytest.mark.parametrize('width', [0, -1, float('nan'), float('inf')])
def test_figure_width(tmp_path, width):
    with pytest.raises(ValueError, match='width_mm'):
        TYPST.export_tree('tree.nwk', tmp_path / 'tree.typ', width_mm=width)
    with pytest.raises(ValueError, match='width_mm'):
        TYPST.export_characters('report.json', tmp_path / 'chart.typ', width_mm=width)


def test_align_summary_per_locus_plot(tmp_path):
    summary = pysegul.AlignmentSummary(
        'nexus', 'dna', str(tmp_path), per_locus=True, plot=TYPST
    )
    outputs = summary.from_dir('tests/align-data')
    assert_plots(outputs)
    assert (Path(outputs['per_locus_dir']) / 'gene_1.csv').exists()
    report = pysegul.load_report(outputs['report'])
    assert len(report['outputs']['files']) == 3 + 4 + len(outputs['plots'])


def test_contig_summary_plot(tmp_path):
    summary = pysegul.ContigSummary('auto', str(tmp_path), plot=TYPST)
    assert_plots(summary.from_dir('tests/contig-data'))


def test_read_summary_plot(tmp_path):
    summary = pysegul.ReadSummary('auto', 'complete', str(tmp_path), plot=TYPST)
    assert_plots(summary.from_dir('tests/raw-data'))


def test_distance_plot(tmp_path):
    distance = pysegul.AlignmentDistance('nexus', 'dna', str(tmp_path), plot=TYPST)
    assert_plots(distance.from_dir('tests/align-data'))


def test_maf_summary_plot(tmp_path):
    summary = pysegul.MafSummary(str(tmp_path), plot=TYPST)
    assert_plots(summary.from_dir('tests/maf-data'))


def test_plot_options_custom():
    pysegul.PlotOptions(
        format='png', palette='okabe-ito', colormap='cividis', cvd='deuteranopia',
        dpi=600,
        )
    pysegul.PlotOptions(format='pdf', archival=True)


@pytest.mark.parametrize('format', ['png', 'svg', 'pdf'])
def test_plot_formats(tmp_path, format):
    plot = pysegul.PlotOptions(format=format, archival=True)
    summary = pysegul.ContigSummary('auto', str(tmp_path), plot=plot)
    try:
        outputs = summary.from_dir('tests/contig-data')
    except ValueError as error:
        if 'No fonts' not in str(error):
            raise
        pytest.skip('No fonts installed')
    assert outputs['plots']
    for path in outputs['plots']:
        assert path.endswith(f'.{format}')
        assert Path(path).stat().st_size > 0


def png_width(path):
    return int.from_bytes(Path(path).read_bytes()[16:20], 'big')


def test_plot_dpi(tmp_path):
    widths = []
    for dpi in (100, 200):
        plot = pysegul.PlotOptions(dpi=dpi)
        summary = pysegul.ContigSummary('auto', str(tmp_path / str(dpi)), plot=plot)
        try:
            outputs = summary.from_dir('tests/contig-data')
        except ValueError as error:
            if 'No fonts' not in str(error):
                raise
            pytest.skip('No fonts installed')
        widths.append(png_width(outputs['plots'][0]))
    assert abs(widths[1] - 2 * widths[0]) <= 2


@pytest.mark.parametrize('options', [
    {'format': 'jpg'},
    {'palette': 'rainbow'},
    {'colormap': 'jet'},
    {'cvd': 'blue'},
    {'dpi': 10},
])
def test_plot_options_invalid(options):
    with pytest.raises(ValueError):
        pysegul.PlotOptions(**options)
