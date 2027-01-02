//! Filter sequences across many sequence files.

use std::path::PathBuf;

use pyo3::prelude::*;
use segul_core::{
    core::sequence::filter::{SeqFilteringParameters, SequenceFiltering as Filtering},
    helper::{
        finder::SeqFileFinder,
        types::{DataType, InputFmt, OutputFmt},
    },
    report::report_path,
};

use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, SEQ_OUTPUT_FMT_ERR, parse,
    parse_checksum, path_str, report_context, to_paths, to_py_err,
};

macro_rules! filter_seq {
    ($self: ident, $params: ident) => {
        let handle = Filtering::new(
            &$self.input_files,
            &$self.input_fmt,
            &$self.datatype,
            &$self.output_path,
            &$self.output_fmt,
            &$params,
        )
        .with_report_context(report_context($self.checksum, $self.input_dir.as_deref()));
        handle.filter_with_report().map_err(to_py_err)?;
        $self.last_report = Some(report_path(&$self.output_path, None));
    };
}

/// Filter sequences. Set the input with `input_files` or `input_dir`,
/// then call a filtering method.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// output_fmt: 'fasta', 'nexus', 'phylip', or their interleaved forms.
#[pyclass]
pub(crate) struct SequenceFiltering {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_path: PathBuf,
    output_fmt: OutputFmt,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl SequenceFiltering {
    #[new]
    #[pyo3(signature = (input_fmt, datatype, output_path, output_fmt, checksum=None, checksum_algorithm=None))]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_path: &str,
        output_fmt: &str,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, SEQ_INPUT_FMT_ERR)?,
            datatype: parse(datatype, SEQ_DATA_TYPE_ERR)?,
            output_path: PathBuf::from(output_path),
            output_fmt: parse(output_fmt, SEQ_OUTPUT_FMT_ERR)?,
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Input sequence files.
    #[setter(input_files)]
    fn set_input_files(&mut self, input_files: Vec<String>) {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
    }

    /// Directory of input sequence files.
    #[setter(input_dir)]
    fn set_input_dir(&mut self, input_dir: &str) {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
    }

    /// Remove sequences shorter than `min_length` (gaps excluded).
    fn minimal_length(&mut self, min_length: usize) -> PyResult<()> {
        let params = SeqFilteringParameters::MinSequenceLength(min_length);
        filter_seq!(self, params);
        Ok(())
    }

    /// Remove sequences longer than `max_length` (gaps excluded).
    fn maximal_length(&mut self, max_length: usize) -> PyResult<()> {
        let params = SeqFilteringParameters::MaxSequenceLength(max_length);
        filter_seq!(self, params);
        Ok(())
    }

    /// Remove sequences whose proportion of gaps is above `max_gap` (0.0 - 1.0).
    fn maximal_gap(&mut self, max_gap: f64) -> PyResult<()> {
        let params = SeqFilteringParameters::PercentMaxGap(max_gap);
        filter_seq!(self, params);
        Ok(())
    }
}
