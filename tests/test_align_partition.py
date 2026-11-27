from os import listdir

import pytest
import pysegul


def test_partition_convert(tmp_path):
    input_paths = [
        "tests/partition-data/partition_codon.txt",
        "tests/partition-data/partition.txt",
    ]
    input_format = "raxml"
    output_format = "nexus"
    datatype = "dna"
    check_partition = True
    output_dir = str(tmp_path.joinpath("results"))
    convert = pysegul.PartitionConversion(
        input_format,
        datatype,
        output_dir,
        output_format,
        check_partition,
    )
    convert.from_files(input_paths)
    assert tmp_path.joinpath("results").exists()
    results = listdir(output_dir)
    assert "report.json" in results
    assert len([f for f in results if not f.endswith("report.json")]) == 2
    assert "partition_codon_partition.nex" in results
    codon_out = tmp_path.joinpath("results", "partition_codon_partition.nex").read_text()
    assert "charset locus1_Subset1 = 1-5\\3;" in codon_out
    assert "charset locus3_Subset3 = 13-15\\3;" in codon_out


def test_partition_convert_merged_and_charpartition(tmp_path):
    raxml_part = tmp_path.joinpath("merged.txt")
    raxml_part.write_text(
        "GTR+I+G, Subset1 = 1-5\\3, 2-5\\3, 11-15\n"
        "HKY+G, Subset2 = 3-5\\3, 6-10\n"
    )
    out_nex_dir = tmp_path.joinpath("out_nex")
    convert_nex = pysegul.PartitionConversion(
        "raxml", "dna", str(out_nex_dir), "nexus", True
    )
    convert_nex.from_files([str(raxml_part)])
    nex_file = out_nex_dir.joinpath("merged_partition.nex")
    nex_text = nex_file.read_text()
    assert "charset Subset1 = 1-5\\3 2-5\\3 11-15;" in nex_text
    assert "charset Subset2 = 3-5\\3 6-10;" in nex_text
    assert "GTR+I+G: Subset1," in nex_text
    assert "HKY+G: Subset2;" in nex_text

    iqtree_part = tmp_path.joinpath("iqtree.nex")
    iqtree_part.write_text(
        "#nexus\n"
        "begin sets;\n"
        "  charset locus1 = 1-5;\n"
        "  charset locus2 = 6-10;\n"
        "  charset locus3 = 11-15;\n"
        "  charpartition mymodels = GTR+F+G4: locus1 locus3, HKY+F+I: locus2;\n"
        "end;\n"
    )
    out_rax_dir = tmp_path.joinpath("out_rax")
    convert_rax = pysegul.PartitionConversion(
        "nexus", "dna", str(out_rax_dir), "raxml", True
    )
    convert_rax.from_files([str(iqtree_part)])
    rax_text = out_rax_dir.joinpath("iqtree_partition.txt").read_text()
    assert "GTR+F+G4, locus1_locus3 = 1-5, 11-15" in rax_text
    assert "HKY+F+I, locus2 = 6-10" in rax_text


def test_partition_convert_invalid_raises_value_error(tmp_path):
    convert = pysegul.PartitionConversion(
        "raxml", "dna", str(tmp_path.joinpath("out")), "nexus", True
    )
    with pytest.raises(ValueError):
        convert.from_files(["tests/partition-data/partition_inv_pos.txt"])
