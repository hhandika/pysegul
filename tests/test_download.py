"""Checks of downloads that need no network."""

import pysegul
import pytest


@pytest.mark.parametrize(
    'options',
    [
        {'content': 'reads'},
        {'source': 'ddbj'},
        {'naming': 'title'},
        {'connections': 0},
        {'gene': 'CYTB'},
        {'trim': True},
    ],
)
def test_invalid_options(tmp_path, options):
    with pytest.raises(ValueError):
        pysegul.SequenceDownload(str(tmp_path), **options)


def test_no_accessions(tmp_path):
    listing = tmp_path / 'accessions.txt'
    listing.write_text('# nothing\n')
    with pytest.raises(ValueError, match='No accessions'):
        pysegul.ReadDownload(str(tmp_path / 'reads')).from_file(str(listing))


def test_existing_files_are_kept(tmp_path):
    existing = tmp_path / 'data.txt'
    existing.write_text('data')
    with pytest.raises(ValueError, match='not empty'):
        pysegul.AssemblyDownload(str(tmp_path)).from_accessions(['GCF_000146045.2'])
    assert existing.read_text() == 'data'


def test_ena_has_no_proteins(tmp_path):
    download = pysegul.SequenceDownload(
        str(tmp_path / 'out'), content='protein', source='ena'
    )
    with pytest.raises(ValueError, match='ENA has no proteins'):
        download.from_accessions(['NP_000509'])


def test_text_that_is_not_an_accession_fails(tmp_path):
    output = tmp_path / 'out'
    outcome = pysegul.SequenceDownload(str(output)).from_accessions(['nope'])
    assert outcome == {
        'files': [],
        'completed': 0,
        'failures': {'nope': 'Not found in GenBank.'},
        'report': None,
    }
    assert not output.exists()


@pytest.mark.parametrize(
    'downloader', [pysegul.ZenodoDownload, pysegul.FigshareDownload]
)
def test_invalid_record_type(tmp_path, downloader):
    download = downloader(str(tmp_path / 'out'))
    with pytest.raises(ValueError, match="'archive'"):
        download.from_record('6459213', types=['pdf'])
