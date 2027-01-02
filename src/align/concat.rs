use std::path::PathBuf;

use pyo3::prelude::*;

use segul_core::{
    core::align::concat::AlignmentConcatenation as ConcatHandler,
    helper::{
        finder::SeqFileFinder,
        types::{DataType, InputFmt, OutputFmt, PartitionFmt},
    },
    report::report_path,
};

use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, SEQ_OUTPUT_FMT_ERR, parse,
    parse_checksum, path_str, report_context, to_paths, to_py_err,
};

use super::PARTITION_FMT_ERR;

/// Concatenate multiple sequence alignments into a single alignment
/// and write a partition file for it.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_dir: Directory for the concatenated alignment.
/// output_fmt: 'fasta', 'nexus', 'phylip', or their interleaved forms
///     ('fasta-int', 'nexus-int', 'phylip-int').
/// partition_fmt: 'charset', 'nexus', or 'raxml'. Add '-codon' for codon partitions.
/// output_prefix: Name of the output files.
#[pyclass]
pub(crate) struct AlignmentConcatenation {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_dir: PathBuf,
    output_fmt: OutputFmt,
    partition_fmt: PartitionFmt,
    output_prefix: Option<String>,
    sort_sequence: bool,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl AlignmentConcatenation {
    #[new]
    #[pyo3(signature = (
        input_fmt,
        datatype,
        output_dir,
        output_fmt,
        partition_fmt,
        output_prefix=None,
        sort_sequence=false,
        checksum=None,
        checksum_algorithm=None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_dir: &str,
        output_fmt: &str,
        partition_fmt: &str,
        output_prefix: Option<String>,
        sort_sequence: bool,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, SEQ_INPUT_FMT_ERR)?,
            datatype: parse(datatype, SEQ_DATA_TYPE_ERR)?,
            output_dir: PathBuf::from(output_dir),
            output_fmt: parse(output_fmt, SEQ_OUTPUT_FMT_ERR)?,
            partition_fmt: parse(partition_fmt, PARTITION_FMT_ERR)?,
            output_prefix,
            sort_sequence,
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Concatenate the given alignment files.
    fn from_files(&mut self, input_files: Vec<String>) -> PyResult<()> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.concat_alignments()
    }

    /// Concatenate the alignment files in a directory.
    fn from_dir(&mut self, input_dir: &str) -> PyResult<()> {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
        self.concat_alignments()
    }
}

impl AlignmentConcatenation {
    fn concat_alignments(&mut self) -> PyResult<()> {
        let prefix = match &self.output_prefix {
            Some(prefix) => PathBuf::from(prefix),
            None => self.output_dir.clone(),
        };
        let mut handle = ConcatHandler::new(
            &self.input_fmt,
            &self.output_dir,
            &self.output_fmt,
            &self.partition_fmt,
            &prefix,
        )
        .with_sort(self.sort_sequence)
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()));
        handle
            .concat_with_report(
                &mut self.input_files,
                &self.datatype,
                self.output_prefix.as_deref(),
            )
            .map_err(to_py_err)?;
        self.last_report = Some(report_path(&self.output_dir, self.output_prefix.as_deref()));
        Ok(())
    }
}
