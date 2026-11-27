//! Trim alignment sites across many alignments at once.

use std::path::PathBuf;

use pyo3::prelude::*;
use segul_core::{
    core::align::trim::{AlignmentTrimming as Trimming, TrimmingParameters},
    helper::{
        finder::SeqFileFinder,
        types::{DataType, InputFmt, OutputFmt},
    },
    report::{ChecksumMode, report_path},
};

use crate::common::{
    SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, SEQ_OUTPUT_FMT_ERR, parse, parse_checksum, path_str,
    report_context, to_paths, to_py_err,
};

/// Trim alignment sites. Set the input with `input_files` or `input_dir`,
/// then call a trimming method.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// output_fmt: 'fasta', 'nexus', 'phylip', or their interleaved forms.
#[pyclass]
pub(crate) struct AlignmentTrimming {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_path: PathBuf,
    output_fmt: OutputFmt,
    checksum: ChecksumMode,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl AlignmentTrimming {
    #[new]
    #[pyo3(signature = (input_fmt, datatype, output_path, output_fmt, checksum=None))]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_path: &str,
        output_fmt: &str,
        checksum: Option<&str>,
    ) -> PyResult<Self> {
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, SEQ_INPUT_FMT_ERR)?,
            datatype: parse(datatype, SEQ_DATA_TYPE_ERR)?,
            output_path: PathBuf::from(output_path),
            output_fmt: parse(output_fmt, SEQ_OUTPUT_FMT_ERR)?,
            checksum: parse_checksum(checksum)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Input alignment files.
    #[setter(input_files)]
    fn set_input_files(&mut self, input_files: Vec<String>) {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
    }

    /// Directory of input alignment files.
    #[setter(input_dir)]
    fn set_input_dir(&mut self, input_dir: &str) {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
    }

    /// Remove sites whose proportion of missing data (gaps and '?')
    /// is above `max_missing` (0.0 - 1.0).
    fn missing_data(&mut self, max_missing: f64) -> PyResult<()> {
        self.trim(TrimmingParameters::MissingData(max_missing))
    }

    /// Trim based on a threshold of parsimony informative sites.
    fn parsimony_inf(&mut self, threshold: usize) -> PyResult<()> {
        self.trim(TrimmingParameters::ParsInf(threshold))
    }
}

impl AlignmentTrimming {
    fn trim(&mut self, params: TrimmingParameters) -> PyResult<()> {
        Trimming::new(
            &self.input_files,
            &self.input_fmt,
            &self.datatype,
            &self.output_path,
            &self.output_fmt,
            &params,
        )
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()))
        .trim_with_report()
        .map_err(to_py_err)?;
        self.last_report = Some(report_path(&self.output_path, None));
        Ok(())
    }
}
