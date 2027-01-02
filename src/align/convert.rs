use std::path::PathBuf;

use pyo3::prelude::*;
use segul_core::{
    core::align::convert::AlignmentConversion as Converter,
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

/// Convert alignments to another format.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// output_fmt: 'fasta', 'nexus', 'phylip', or their interleaved forms.
/// sort_sequence: Sort sequences by ID.
#[pyclass]
pub(crate) struct AlignmentConversion {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_path: PathBuf,
    output_fmt: OutputFmt,
    sort_sequence: bool,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl AlignmentConversion {
    #[new]
    #[pyo3(signature = (input_fmt, datatype, output_path, output_fmt, sort_sequence=false, checksum=None, checksum_algorithm=None))]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_path: &str,
        output_fmt: &str,
        sort_sequence: bool,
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

    /// Convert the given alignment files.
    fn from_files(&mut self, input_files: Vec<String>) -> PyResult<()> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.convert_alignments()
    }

    /// Convert the alignment files in a directory.
    fn from_dir(&mut self, input_dir: &str) -> PyResult<()> {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
        self.convert_alignments()
    }
}

impl AlignmentConversion {
    fn convert_alignments(&mut self) -> PyResult<()> {
        let handle = Converter::new(
            &self.input_fmt,
            &self.output_fmt,
            &self.datatype,
            self.sort_sequence,
        )
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()));
        handle
            .convert_with_report(&self.input_files, &self.output_path)
            .map_err(to_py_err)?;
        self.last_report = Some(report_path(&self.output_path, None));
        Ok(())
    }
}
