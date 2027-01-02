//! Translate DNA to amino acids.

use std::path::PathBuf;

use pyo3::prelude::*;
use segul_core::{
    core::sequence::translate::SequenceTranslation as Translate,
    helper::{
        finder::SeqFileFinder,
        types::{DataType, GeneticCodes, InputFmt, OutputFmt},
    },
    report::report_path,
};

use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, SEQ_OUTPUT_FMT_ERR, parse,
    parse_checksum, path_str, report_context, to_paths, to_py_err,
};

const TRANSLATION_TABLE_ERR: &str =
    "Invalid translation table. Visit: https://www.segul.app/docs/cli-usage/translate";

/// Translate DNA sequences to amino acids.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// output_format: 'fasta', 'nexus', 'phylip', or their interleaved forms.
/// table: NCBI genetic code number, e.g. '1' for the standard code.
/// reading_frame: 1, 2, or 3. Detected for each file when not set.
#[pyclass]
pub(crate) struct SequenceTranslation {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_path: PathBuf,
    output_format: OutputFmt,
    translation_table: GeneticCodes,
    reading_frame: Option<usize>,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl SequenceTranslation {
    #[new]
    #[pyo3(signature = (
        input_fmt,
        datatype,
        output_path,
        output_format,
        table="1",
        reading_frame=None,
        checksum=None,
        checksum_algorithm=None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_path: &str,
        output_format: &str,
        table: &str,
        reading_frame: Option<usize>,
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
            translation_table: parse(table, TRANSLATION_TABLE_ERR)?,
            reading_frame,
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Translate the given sequence files.
    fn from_files(&mut self, input_files: Vec<String>) -> PyResult<()> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.translate()
    }

    /// Translate the sequence files in a directory.
    fn from_dir(&mut self, input_dir: &str) -> PyResult<()> {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
        self.translate()
    }
}

impl SequenceTranslation {
    fn translate(&mut self) -> PyResult<()> {
        let handle = Translate::new(
            &self.input_fmt,
            &self.translation_table,
            &self.datatype,
            &self.output_format,
        )
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()));
        match self.reading_frame {
            Some(frame) => handle
                .translate_with_report(&self.input_files, frame, &self.output_path)
                .map_err(to_py_err)?,
            None => handle
                .translate_all_autoframe_with_report(&self.input_files, &self.output_path)
                .map_err(to_py_err)?,
        };
        self.last_report = Some(report_path(&self.output_path, None));
        Ok(())
    }
}
