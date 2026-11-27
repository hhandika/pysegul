from os import listdir

import pytest
import pysegul


def test_align_split(tmp_path):
    input_alignment = "tests/split-data/split-data.nex"
    input_format = "nexus"
    datatype = "dna"
    partition_format = "nexus"
    output_format = "fasta"
    check_partition = True
    input_partition = "tests/split-data/split-data_partition.nex"
    output_dir = str(tmp_path.joinpath("results"))
    split = pysegul.AlignmentSplitting(
        input_alignment,
        input_format,
        datatype,
        output_dir,
        output_format,
        partition_format,
        check_partition,
        input_partition=input_partition,
    )
    split.split()
    assert tmp_path.joinpath("results").exists()
    results = listdir(output_dir)
    assert "report.json" in results
    assert len([f for f in results if not f.endswith("report.json")]) == 4


def test_align_split_merged_and_strided(tmp_path):
    aln = tmp_path.joinpath("aln.fas")
    aln.write_text(">T1\nAAAAAGGGGGTTTTT\n>T2\nAAAAAGGGGGCCCCC\n")
    part = tmp_path.joinpath("merged.nex")
    part.write_text(
        "#nexus\n"
        "begin sets;\n"
        "  charset pos12 = 1-5\\3 2-5\\3;\n"
        "  charset pos3 = 3-5\\3;\n"
        "  charset rest = 11-15 6-10;\n"
        "end;\n"
    )
    output_dir = tmp_path.joinpath("split_out")
    split = pysegul.AlignmentSplitting(
        str(aln),
        "fasta",
        "dna",
        str(output_dir),
        "fasta",
        "nexus",
        True,
        input_partition=str(part),
    )
    split.split()
    pos12 = output_dir.joinpath("pos12.fas").read_text()
    rest = output_dir.joinpath("rest.fas").read_text()
    # 1-5\3 (1,4) + 2-5\3 (2,5) sorted ascending -> AAAA
    assert "AAAA\n" in pos12
    # 11-15 + 6-10 sorted ascending -> GGGGGCCCCC for T2
    assert "GGGGGCCCCC\n" in rest


def test_align_split_out_of_bounds_raises_value_error(tmp_path):
    aln = tmp_path.joinpath("aln.fas")
    aln.write_text(">T1\nACGT\n")
    part = tmp_path.joinpath("oob.txt")
    part.write_text("DNA, locus1 = 1-10\n")
    split = pysegul.AlignmentSplitting(
        str(aln),
        "fasta",
        "dna",
        str(tmp_path.joinpath("out")),
        "fasta",
        "raxml",
        True,
        input_partition=str(part),
    )
    with pytest.raises(ValueError, match="exceeds alignment length"):
        split.split()
