"""Type stubs for pysegul, Python bindings for SEGUL."""

from os import PathLike
from typing import Any, Dict, List, Optional, Tuple, TypedDict, Union, final

# Output paths returned by the summary classes. Missing outputs are None.
# Summary classes also return 'plots', a list of chart paths.
_OutputPaths = Dict[str, Any]

_RenamedTips = Optional[List[Tuple[str, str]]]

class _AlignmentSummaryPaths(TypedDict):
    locus: str
    taxon: str
    text: str
    report: str
    per_locus_dir: Optional[str]
    plots: List[str]

def alphabet() -> str: ...

# Downloads

class _DownloadOutcome(TypedDict):
    files: List[str]
    completed: int
    # Reasons by accession.
    failures: Dict[str, str]
    report: Optional[str]

@final
class AssemblyDownload:
    def __new__(
        cls,
        output_path: str,
        source: str = "genbank",
        connections: Optional[int] = None,
        ncbi_api_key: Optional[str] = None,
    ) -> "AssemblyDownload": ...
    def from_accessions(self, accessions: List[str]) -> _DownloadOutcome: ...
    def from_file(self, path: str) -> _DownloadOutcome: ...

@final
class ReadDownload:
    def __new__(
        cls,
        output_path: str,
        connections: Optional[int] = None,
    ) -> "ReadDownload": ...
    def from_accessions(self, accessions: List[str]) -> _DownloadOutcome: ...
    def from_file(self, path: str) -> _DownloadOutcome: ...

@final
class SequenceDownload:
    def __new__(
        cls,
        output_path: str,
        content: str = "nucleotide",
        source: str = "genbank",
        gene: Optional[str] = None,
        trim: bool = False,
        split: bool = False,
        naming: str = "species",
        connections: Optional[int] = None,
        ncbi_api_key: Optional[str] = None,
    ) -> "SequenceDownload": ...
    def from_accessions(self, accessions: List[str]) -> _DownloadOutcome: ...
    def from_file(self, path: str) -> _DownloadOutcome: ...

@final
class ZenodoDownload:
    def __new__(
        cls,
        output_path: str,
        connections: Optional[int] = None,
    ) -> "ZenodoDownload": ...
    def from_record(
        self,
        record: str,
        types: Optional[List[str]] = None,
        files: Optional[List[str]] = None,
    ) -> _DownloadOutcome: ...
    # Sizes in bytes by file name.
    @staticmethod
    def list_files(
        record: str, types: Optional[List[str]] = None
    ) -> Dict[str, Optional[int]]: ...

@final
class FigshareDownload:
    def __new__(
        cls,
        output_path: str,
        connections: Optional[int] = None,
    ) -> "FigshareDownload": ...
    def from_record(
        self,
        record: str,
        types: Optional[List[str]] = None,
        files: Optional[List[str]] = None,
    ) -> _DownloadOutcome: ...
    # Sizes in bytes by file name.
    @staticmethod
    def list_files(
        record: str, types: Optional[List[str]] = None
    ) -> Dict[str, Optional[int]]: ...

# Reports

def load_align_report(path: str) -> Dict[str, Any]: ...
def load_contig_report(path: str) -> Dict[str, Any]: ...
def load_distance_report(path: str) -> Dict[str, Any]: ...
def load_read_report(path: str, qc_profile: Optional[str] = None) -> Dict[str, Any]: ...
def load_report(path: str) -> Dict[str, Any]: ...
def verify_report(
    path: str,
    scope: str = "all",
    input_dir: Optional[str] = None,
    output_dir: Optional[str] = None,
) -> Dict[str, Any]: ...
def run_report(
    path: str,
    output_dir: str,
    input_dir: Optional[str] = None,
    checksum: Optional[str] = None,
    verify_inputs: bool = True,
    input: Optional[str] = None,
    checksum_algorithm: Optional[str] = None,
) -> Dict[str, Any]: ...
def run_workflow(
    path: str,
    output_dir: str,
    input_dir: Optional[str] = None,
    checksum: Optional[str] = None,
    verify_inputs: bool = True,
    checksum_algorithm: Optional[str] = None,
) -> List[Dict[str, Any]]: ...
def export_workflow(
    report_paths: List[str],
    output_path: str,
    name: Optional[str] = None,
) -> Dict[str, Any]: ...
def export_methods(
    report_path: str,
    format: str = "markdown",
    include_chain: bool = True,
    output_path: Optional[str] = None,
) -> str: ...

# Plots

@final
class PlotOptions:
    def __new__(
        cls,
        format: str = "png",
        font: Optional[str] = None,
        palette: str = "dark2",
        colormap: str = "viridis",
        cvd: Optional[str] = None,
        dpi: int = 300,
        archival: bool = False,
    ) -> "PlotOptions": ...
    def export_tree(
        self,
        tree: Union[str, PathLike[str]],
        output: Union[str, PathLike[str]],
        *,
        width_mm: float = 85.0,
        labels: Optional[Dict[str, str]] = None,
    ) -> None: ...
    def export_characters(
        self,
        report: Union[str, PathLike[str]],
        output: Union[str, PathLike[str]],
        *,
        width_mm: float = 85.0,
    ) -> None: ...

# Alignments

@final
class AlignmentConcatenation:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_dir: str,
        output_fmt: str,
        partition_fmt: str,
        output_prefix: Optional[str] = None,
        sort_sequence: bool = False,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "AlignmentConcatenation": ...
    def from_files(self, input_files: List[str]) -> None: ...
    def from_dir(self, input_dir: str) -> None: ...

@final
class AlignmentConversion:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        output_fmt: str,
        sort_sequence: bool = False,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "AlignmentConversion": ...
    def from_files(self, input_files: List[str]) -> None: ...
    def from_dir(self, input_dir: str) -> None: ...

@final
class AlignmentDistance:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        model: str = "p",
        triangle: str = "full",
        diagonal: Optional[str] = None,
        long_format: bool = False,
        output_prefix: Optional[str] = None,
        plot: Optional[PlotOptions] = None,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "AlignmentDistance": ...
    def group_by_delimiter(self, delimiter: str, fields: int) -> None: ...
    def group_by_regex(self, pattern: str) -> None: ...
    def group_by_file(self, path: str) -> None: ...
    def group_auto(self) -> None: ...
    def from_files(self, input_files: List[str]) -> _OutputPaths: ...
    def from_dir(self, input_dir: str) -> _OutputPaths: ...

@final
class AlignmentFiltering:
    input_files: List[str]
    input_dir: str
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        output_fmt: str,
        is_concat: bool = False,
        prefix: Optional[str] = None,
        partition_fmt: Optional[str] = None,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "AlignmentFiltering": ...
    def minimal_taxa(self, percent_taxa: float) -> None: ...
    def minimal_taxa_count(self, min_taxa: int) -> None: ...
    def minimal_length(self, min_length: int) -> None: ...
    def maximal_length(self, max_length: int) -> None: ...
    def minimal_parsimony_inf(self, min_parsimony: int) -> None: ...
    def maximal_parsimony_inf(self, max_parsimony: int) -> None: ...
    def percent_informative(self, percent_informative: float) -> None: ...
    def missing_data(self, max_missing: float) -> None: ...
    def contain_taxa(self, taxon_id: List[str]) -> None: ...

@final
class AlignmentSplitting:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_path: str,
        input_fmt: str,
        datatype: str,
        output_dir: str,
        output_fmt: str,
        partition_fmt: str,
        check_partition: bool = True,
        input_partition: Optional[str] = None,
        output_prefix: Optional[str] = None,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "AlignmentSplitting": ...
    def split(self) -> None: ...

@final
class AlignmentSummary:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        summary_interval: int = 5,
        output_prefix: Optional[str] = None,
        per_locus: bool = False,
        plot: Optional[PlotOptions] = None,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "AlignmentSummary": ...
    def from_files(self, input_files: List[str]) -> _AlignmentSummaryPaths: ...
    def from_dir(self, input_dir: str) -> _AlignmentSummaryPaths: ...

@final
class AlignmentTrimming:
    input_files: List[str]
    input_dir: str
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        output_fmt: str,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "AlignmentTrimming": ...
    def missing_data(self, max_missing: float) -> None: ...
    def parsimony_inf(self, threshold: int) -> None: ...
    def trim(
        self,
        *,
        max_missing: Optional[float] = None,
        auto_gap: bool = False,
        min_pars_inf: Optional[int] = None,
        remove_singletons: bool = False,
        max_entropy: Optional[float] = None,
        entropy_window: int = 0,
        codon: bool = False,
        ends_only: bool = False,
        min_block: Optional[int] = None,
        save_removed: bool = False,
        partition: Optional[str] = None,
    ) -> None: ...

@final
class AlignmentUnalignment:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        output_fmt: str = "fasta",
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "AlignmentUnalignment": ...
    def from_files(self, input_files: List[str]) -> None: ...
    def from_dir(self, input_dir: str) -> None: ...

@final
class PartitionConversion:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_dir: str,
        output_fmt: str,
        check_partition: bool = True,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "PartitionConversion": ...
    def from_files(self, input_files: List[str]) -> None: ...

# Genomics

@final
class ReadSummary:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        mode: str,
        output_path: str,
        output_prefix: Optional[str] = None,
        phred: str = "auto",
        dup_sketch_size: int = 100000,
        plot: Optional[PlotOptions] = None,
        qc_profile: str = "auto",
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "ReadSummary": ...
    def from_files(self, input_files: List[str]) -> _OutputPaths: ...
    def from_dir(self, input_dir: str) -> _OutputPaths: ...

@final
class ContigSummary:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        output_dir: str,
        output_prefix: Optional[str] = None,
        plot: Optional[PlotOptions] = None,
        checksum: Optional[str] = None,
        min_length: int = 0,
        checksum_algorithm: Optional[str] = None,
    ) -> "ContigSummary": ...
    def from_files(self, input_files: List[str]) -> _OutputPaths: ...
    def from_dir(self, input_dir: str) -> _OutputPaths: ...

@final
class MafConversion:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        output_path: str,
        output_fmt: str = "fasta",
        group_by: str = "block",
        bed: Optional[str] = None,
        clip: bool = True,
        strand_aware: bool = False,
        full_source_name: bool = False,
        ref_species: Optional[str] = None,
        species: Optional[List[str]] = None,
        min_block_len: Optional[int] = None,
        min_species: Optional[int] = None,
        min_score: Optional[float] = None,
        write_unmatched: bool = False,
        output_prefix: Optional[str] = None,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "MafConversion": ...
    def from_files(self, input_files: List[str]) -> Dict[str, int]: ...
    def from_dir(self, input_dir: str) -> Dict[str, int]: ...

@final
class MafSummary:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        output_path: str,
        output_prefix: Optional[str] = None,
        full_source_name: bool = False,
        ref_species: Optional[str] = None,
        species: Optional[List[str]] = None,
        plot: Optional[PlotOptions] = None,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "MafSummary": ...
    def from_files(self, input_files: List[str]) -> _OutputPaths: ...
    def from_dir(self, input_dir: str) -> _OutputPaths: ...

# Sequences

@final
class IDExtraction:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        map_id: bool = False,
        output_prefix: Optional[str] = None,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "IDExtraction": ...
    def from_files(self, input_files: List[str]) -> None: ...
    def from_dir(self, input_dir: str) -> None: ...

@final
class SequenceAddition:
    input_files: List[str]
    input_dir: str
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        output_fmt: str = "fasta",
        added_only: bool = False,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "SequenceAddition": ...
    def add_to_files(self, dest_files: List[str], dest_fmt: str = "auto") -> None: ...
    def add_to_dir(self, dest_dir: str, dest_fmt: str = "auto") -> None: ...
    def add_to_file(self, dest_file: str, include_filename: bool = False) -> None: ...

@final
class SequenceExtraction:
    input_files: List[str]
    input_dir: str
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        output_format: str,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "SequenceExtraction": ...
    def extract_regex(self, regex: str) -> None: ...
    def extract_id_list(self, list: List[str]) -> None: ...
    def extract_id_file(self, path: str) -> None: ...

@final
class SequenceFiltering:
    input_files: List[str]
    input_dir: str
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        output_fmt: str,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "SequenceFiltering": ...
    def minimal_length(self, min_length: int) -> None: ...
    def maximal_length(self, max_length: int) -> None: ...
    def maximal_gap(self, max_gap: float) -> None: ...

@final
class SequenceRemoval:
    input_files: List[str]
    input_dir: str
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        output_format: str,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "SequenceRemoval": ...
    def remove_regex(self, regex: str) -> None: ...
    def remove_id_list(self, id: List[str]) -> None: ...

@final
class SequenceRenaming:
    input_files: List[str]
    input_dir: str
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        output_format: str,
        dry_run: bool = False,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "SequenceRenaming": ...
    def replace_id(self, names: List[Tuple[str, str]]) -> None: ...
    def replace_id_from_file(self, path: str) -> None: ...
    def remove_string(self, input_str: str) -> None: ...
    def remove_regex(self, regex: str, all: bool = False) -> None: ...
    def replace_string(self, from_: str, /, to: str) -> None: ...
    def replace_regex(self, regex: str, to: str, all: bool = False) -> None: ...

@final
class SequenceTranslation:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        output_format: str,
        table: str = "1",
        reading_frame: Optional[int] = None,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "SequenceTranslation": ...
    def from_files(self, input_files: List[str]) -> None: ...
    def from_dir(self, input_dir: str) -> None: ...

@final
class SequenceTranspose:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        output_fmt: str = "fasta",
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "SequenceTranspose": ...
    def from_files(self, input_files: List[str]) -> None: ...
    def from_dir(self, input_dir: str) -> None: ...

# Trees

@final
class TreeCollapse:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        output_path: str,
        cutoff: float,
        output_fmt: str = "newick",
        support_value: Optional[str] = None,
        translate: bool = True,
        strip_annotations: bool = False,
        gzip: bool = False,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "TreeCollapse": ...
    def from_files(self, input_files: List[str]) -> None: ...
    def from_dir(self, input_dir: str) -> None: ...

@final
class TreeConversion:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        output_path: str,
        output_fmt: str = "newick",
        translate: bool = True,
        strip_annotations: bool = False,
        gzip: bool = False,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "TreeConversion": ...
    def from_files(self, input_files: List[str]) -> None: ...
    def from_dir(self, input_dir: str) -> None: ...

@final
class TreeDistance:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        output_path: str,
        metric: str = "rf",
        target: Optional[str] = None,
        against: Optional[str] = None,
        burnin: Union[int, float, str, None] = None,
        thin: Optional[int] = None,
        sample: Optional[int] = None,
        rooted: Optional[bool] = None,
        allow_partial_taxa: bool = False,
        triangle: str = "full",
        diagonal: str = "zero",
        long_format: bool = False,
        output_prefix: Optional[str] = None,
        plot: Optional[PlotOptions] = None,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "TreeDistance": ...
    def from_files(self, input_files: List[str]) -> _OutputPaths: ...
    def from_dir(self, input_dir: str) -> _OutputPaths: ...

@final
class TreeInference:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        datatype: str,
        output_path: str,
        method: str = "nj",
        model: str = "jc69",
        output_fmt: str = "newick",
        bootstrap: int = 0,
        seed: int = 42,
        outgroup: Optional[List[str]] = None,
        midpoint: bool = False,
        search: str = "auto",
        swap: str = "tbr",
        replicates: int = 10,
        gap_mode: str = "missing",
        mp_branch_lengths: str = "acctran",
        single_file: bool = False,
        translate: bool = True,
        gzip: bool = False,
        output_prefix: Optional[str] = None,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "TreeInference": ...
    def from_files(self, input_files: List[str]) -> _OutputPaths: ...
    def from_dir(self, input_dir: str) -> _OutputPaths: ...

@final
class TreeRenaming:
    input_files: List[str]
    input_dir: str
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        output_path: str,
        output_fmt: str = "newick",
        dry_run: bool = False,
        translate: bool = True,
        strip_annotations: bool = False,
        gzip: bool = False,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "TreeRenaming": ...
    # Renaming methods return (old name, new name) pairs in a dry run.
    def replace_id(self, names: List[Tuple[str, str]]) -> _RenamedTips: ...
    def replace_id_from_file(self, path: str) -> _RenamedTips: ...
    def remove_string(self, input_str: str) -> _RenamedTips: ...
    def remove_regex(self, regex: str, all: bool = False) -> _RenamedTips: ...
    def replace_string(self, from_: str, /, to: str) -> _RenamedTips: ...
    def replace_regex(self, regex: str, to: str, all: bool = False) -> _RenamedTips: ...

@final
class TreeSummary:
    @property
    def report_path(self) -> Optional[str]: ...
    def __new__(
        cls,
        input_fmt: str,
        output_path: str,
        method: str = "mcc",
        target: Optional[str] = None,
        burnin: Union[int, float, str, None] = None,
        min_clade_prob: Optional[float] = None,
        rooted: Optional[bool] = None,
        mcc_scoring: str = "log-product",
        branch_lengths: str = "mean",
        support_format: str = "proportion",
        support_placement: str = "auto",
        hpd: float = 0.95,
        summarize_annotations: bool = True,
        allow_partial_taxa: bool = False,
        outgroup: Optional[List[str]] = None,
        midpoint: bool = False,
        output_fmt: str = "newick",
        translate: bool = True,
        strip_annotations: bool = False,
        gzip: bool = False,
        output_prefix: Optional[str] = None,
        checksum: Optional[str] = None,
        checksum_algorithm: Optional[str] = None,
    ) -> "TreeSummary": ...
    def from_files(self, input_files: List[str]) -> _OutputPaths: ...
    def from_dir(self, input_dir: str) -> _OutputPaths: ...
