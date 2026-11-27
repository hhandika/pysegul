import pysegul

from os import listdir

def test_id_extraction(tmp_path):
    input_dir = 'tests/align-data'
    input_format = 'nexus'
    datatype = 'dna'
    map_id = False
    prefix = 'concatenated'
    output_path = tmp_path.joinpath('results')
    output_dir = str(output_path)
    concat = pysegul.IDExtraction(
        input_format,  
        datatype, 
        output_dir, 
        map_id, 
        prefix
        )
    concat.from_dir(input_dir)
    assert output_path.exists()
    # Check if the output directory contains the expected files
    results = listdir(output_path)
    assert 'concatenated_report.json' in results
    assert len([f for f in results if not f.endswith('report.json')]) == 1

def test_id_mapping(tmp_path):
    output_path = tmp_path.joinpath('results')
    ids = pysegul.IDExtraction('nexus', 'dna', str(output_path), True, 'ids')
    ids.from_dir('tests/align-data')
    results = listdir(output_path)
    assert 'ids_report.json' in results
    assert len([f for f in results if not f.endswith('report.json')]) == 2
