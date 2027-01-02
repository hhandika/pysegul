//! Remove sequences across multiple files or a directory.

use std::path::PathBuf;

use pyo3::prelude::*;
use segul_core::{
    core::sequence::remove::{SeqRemovalParameters as RemoveOpts, SequenceRemoval as Remove},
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

macro_rules! remove_seq {
    ($self: ident, $input_files: ident, $params: ident) => {
        let handle = Remove::new(
            &$self.input_fmt,
            &$self.datatype,
            &$self.output_path,
            &$self.output_format,
            &$params,
        )
        .with_report_context(report_context($self.checksum, $self.input_dir.as_deref()));
        handle
            .remove_with_report(&$self.$input_files)
            .map_err(to_py_err)?;
        $self.last_report = Some(report_path(&$self.output_path, None));
    };
}

/// Remove sequences by ID or regular expression. Set the input with
/// `input_files` or `input_dir`, then call a removal method.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// output_format: 'fasta', 'nexus', 'phylip', or their interleaved forms.
#[pyclass]
pub(crate) struct SequenceRemoval {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_path: PathBuf,
    output_format: OutputFmt,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl SequenceRemoval {
    #[new]
    #[pyo3(signature = (input_fmt, datatype, output_path, output_format, checksum=None, checksum_algorithm=None))]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_path: &str,
        output_format: &str,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, SEQ_INPUT_FMT_ERR)?,
            datatype: parse(datatype, SEQ_DATA_TYPE_ERR)?,
            output_path: PathBuf::from(output_path),
            output_format: parse(output_format, SEQ_OUTPUT_FMT_ERR)?,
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

    /// Remove sequences whose IDs match a regular expression.
    fn remove_regex(&mut self, regex: String) -> PyResult<()> {
        let parameters = RemoveOpts::Regex(regex);
        remove_seq!(self, input_files, parameters);
        Ok(())
    }

    /// Remove sequences with the given IDs.
    fn remove_id_list(&mut self, id: Vec<String>) -> PyResult<()> {
        let parameters = RemoveOpts::Id(id);
        remove_seq!(self, input_files, parameters);
        Ok(())
    }
}
