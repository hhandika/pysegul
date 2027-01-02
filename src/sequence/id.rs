//! Extract unique IDs across many sequenc files.

use std::path::PathBuf;

use pyo3::prelude::*;
use segul_core::{
    core::sequence::id::SequenceID,
    helper::{
        finder::SeqFileFinder,
        types::{DataType, InputFmt},
    },
    report::report_path,
};

use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, parse, parse_checksum, path_str,
    report_context, to_paths, to_py_err,
};

/// Extract unique IDs across many sequence files.
/// Can also write a file mapping each ID to the files that contain it.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// map_id: Also write the ID map.
/// output_prefix: Name of the output files.
#[pyclass]
pub(crate) struct IDExtraction {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_path: PathBuf,
    output_prefix: Option<String>,
    map_id: bool,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl IDExtraction {
    #[new]
    #[pyo3(signature = (input_fmt, datatype, output_path, map_id=false, output_prefix=None, checksum=None, checksum_algorithm=None))]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_path: &str,
        map_id: bool,
        output_prefix: Option<String>,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, SEQ_INPUT_FMT_ERR)?,
            datatype: parse(datatype, SEQ_DATA_TYPE_ERR)?,
            output_path: PathBuf::from(output_path),
            output_prefix,
            map_id,
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Extract IDs from the given sequence files.
    fn from_files(&mut self, input_files: Vec<String>) -> PyResult<()> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.extract()
    }

    /// Extract IDs from the sequence files in a directory.
    fn from_dir(&mut self, input_dir: &str) -> PyResult<()> {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
        self.extract()
    }
}

impl IDExtraction {
    fn extract(&mut self) -> PyResult<()> {
        let handle = SequenceID::new(
            &self.input_files,
            &self.input_fmt,
            &self.datatype,
            &self.output_path,
            self.output_prefix.as_deref(),
        )
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()));
        handle.run_with_report(self.map_id).map_err(to_py_err)?;
        self.last_report = Some(report_path(
            &self.output_path,
            self.output_prefix.as_deref(),
        ));
        Ok(())
    }
}
