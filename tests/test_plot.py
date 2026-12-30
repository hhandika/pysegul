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
