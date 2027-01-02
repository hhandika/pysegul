//! Extract sequences from many sequence files.

use std::path::{Path, PathBuf};

use pyo3::{exceptions::PyFileNotFoundError, prelude::*};
use segul_core::core::sequence::extract::{
    SeqExtractionParameters as ExtractOpts, SequenceExtraction as Extract,
};
use segul_core::helper::types::{DataType, OutputFmt};
use segul_core::helper::{finder::SeqFileFinder, types::InputFmt};
use segul_core::parser::txt;
use segul_core::report::{
    report_path,
    spec::{SequenceExtractParams, canonical},
};

use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, SEQ_OUTPUT_FMT_ERR, parse,
    parse_checksum, path_str, report_context, to_paths, to_py_err,
};

macro_rules! extract_seq {
    ($self: ident, $parameters: ident, $mode: expr, $ids: expr, $regex: expr, $auxiliary: expr) => {
        let handle = Extract::new(
            &$self.input_fmt,
            &$self.datatype,
            &$parameters,
            &$self.output_path,
            &$self.output_format,
        )
        .with_report_context(report_context($self.checksum, $self.input_dir.as_deref()));
        let report_params = SequenceExtractParams {
            input_format: canonical::input_fmt(&$self.input_fmt).to_string(),
            datatype: canonical::datatype(&$self.datatype).to_string(),
            output_format: canonical::output_fmt(&$self.output_format).to_string(),
            mode: String::from($mode),
            ids: $ids,
            regex: $regex,
        };
        handle
            .extract_with_report(&$self.input_files, report_params, $auxiliary)
            .map_err(to_py_err)?;
        $self.last_report = Some(report_path(&$self.output_path, None));
    };
}

/// Extract sequences by ID or regular expression. Set the input with
/// `input_files` or `input_dir`, then call an extraction method.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// output_format: 'fasta', 'nexus', 'phylip', or their interleaved forms.
#[pyclass]
pub(crate) struct SequenceExtraction {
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
impl SequenceExtraction {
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

    /// Extract sequences whose IDs match a regular expression (Rust regex syntax).
    fn extract_regex(&mut self, regex: String) -> PyResult<()> {
        let params = ExtractOpts::Regex(regex.clone());
        extract_seq!(self, params, "regex", None, Some(regex), &[]);
        Ok(())
    }

    /// Extract sequences with the given IDs.
    fn extract_id_list(&mut self, list: Vec<String>) -> PyResult<()> {
        let params = ExtractOpts::Id(list.clone());
        extract_seq!(self, params, "id", Some(list), None, &[]);
        Ok(())
    }

    /// Extract sequences with the IDs listed in a text file, one per line.
    fn extract_id_file(&mut self, path: &str) -> PyResult<()> {
        let path = Path::new(path);
        if !path.is_file() {
            return Err(PyFileNotFoundError::new_err(format!(
                "File does not exist: {}",
                path.display()
            )));
        }
        let ids = txt::parse_text_file(path);
        let params = ExtractOpts::Id(ids);
        let auxiliary = [(String::from("id_file"), path.to_path_buf())];
        extract_seq!(self, params, "id", None, None, &auxiliary);
        Ok(())
    }
}
