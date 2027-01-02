//! Convert alignments to unaligned sequences by removing gaps and missing data.

use std::path::PathBuf;

use pyo3::prelude::*;
use segul_core::{
    core::align::unalign::UnalignAlignment,
    helper::{
        finder::SeqFileFinder,
        types::{DataType, InputFmt, OutputFmt},
    },
    report::report_path,
};

use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, parse, parse_checksum, parse_fasta_fmt,
    path_str, report_context, to_paths, to_py_err,
};

/// Remove gaps and missing data from alignments.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// output_fmt: 'fasta' or 'fasta-int'.
#[pyclass]
pub(crate) struct AlignmentUnalignment {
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
impl AlignmentUnalignment {
    #[new]
    #[pyo3(signature = (input_fmt, datatype, output_path, output_fmt="fasta", checksum=None, checksum_algorithm=None))]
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
            output_fmt: parse_fasta_fmt(output_fmt)?,
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Unalign the given alignment files.
    fn from_files(&mut self, input_files: Vec<String>) -> PyResult<()> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.unalign()
    }

    /// Unalign the alignment files in a directory.
    fn from_dir(&mut self, input_dir: &str) -> PyResult<()> {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
        self.unalign()
    }
}

impl AlignmentUnalignment {
    fn unalign(&mut self) -> PyResult<()> {
        UnalignAlignment::new(
            &self.input_files,
            &self.input_fmt,
            &self.datatype,
            &self.output_path,
            &self.output_fmt,
        )
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()))
        .unalign_with_report()
        .map_err(to_py_err)?;
        self.last_report = Some(report_path(&self.output_path, None));
        Ok(())
    }
}
