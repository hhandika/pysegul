//! Shared error messages and conversions between Python and segul-core.

use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use segul_core::{
    helper::types::OutputFmt,
    report::{ChecksumMode, FrontendInfo, ReportContext, RunReport},
};

pub const CHECKSUM_ERR: &str =
    "Invalid checksum mode. Valid options: 'none', 'outputs', 'inputs', 'all'";

pub const SEQ_OUTPUT_FMT_ERR: &str = "Invalid output format. \
    Valid options: 'fasta', 'nexus', 'phylip', \
    'fasta-int', 'nexus-int', 'phylip-int'";

pub const SEQ_INPUT_FMT_ERR: &str =
    "Invalid input format. Valid options: 'auto', 'fasta', 'nexus', 'phylip'";
pub const SEQ_DATA_TYPE_ERR: &str = "Invalid data type. Valid options: 'dna', 'aa', 'ignore'";
pub const FASTA_OUTPUT_FMT_ERR: &str = "Invalid output format. Valid options: 'fasta', 'fasta-int'";

/// Parse a user option, raising `ValueError` with `err` when it is invalid.
pub fn parse<T: FromStr>(value: &str, err: &str) -> PyResult<T> {
    value
        .parse()
        .map_err(|_| PyValueError::new_err(format!("{} Got '{}'.", err, value)))
}

/// Parse a FASTA output format, the only format for unaligned output.
pub fn parse_fasta_fmt(value: &str) -> PyResult<OutputFmt> {
    match value {
        "fasta" => Ok(OutputFmt::Fasta),
        "fasta-int" => Ok(OutputFmt::FastaInt),
        _ => Err(PyValueError::new_err(format!(
            "{} Got '{}'.",
            FASTA_OUTPUT_FMT_ERR, value
        ))),
    }
}

pub fn to_py_err<E: Display>(e: E) -> PyErr {
    PyValueError::new_err(format!("{:#}", e))
}

pub fn to_paths(files: Vec<String>) -> Vec<PathBuf> {
    files.into_iter().map(PathBuf::from).collect()
}

pub fn path_str(path: &Path) -> String {
    path.display().to_string()
}

/// Output paths returned to Python as a dict of name to path.
/// Missing outputs are `None`.
pub fn output_dict<'py>(
    py: Python<'py>,
    outputs: &[(&str, Option<&Path>)],
) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    for (name, path) in outputs {
        dict.set_item(name, path.map(path_str))?;
    }
    Ok(dict)
}

/// Parse an optional checksum mode string, falling back to `SEGUL_CHECKSUM` / `none`.
pub fn parse_checksum(value: Option<&str>) -> PyResult<ChecksumMode> {
    match value {
        Some(raw) => parse(raw, CHECKSUM_ERR),
        None => Ok(ChecksumMode::from_env()),
    }
}

/// Build a [`ReportContext`] attributing the run to `pysegul`.
pub fn report_context(checksum: ChecksumMode, input_dir: Option<&Path>) -> ReportContext {
    ReportContext::new(FrontendInfo::python(env!("CARGO_PKG_VERSION")), checksum)
        .with_input_dir(input_dir.map(Path::to_path_buf))
}

/// Append chart paths written after a task to its unified `report.json`.
pub fn append_plots_to_report(
    report_path: &Path,
    output_dir: &Path,
    plots: &[String],
) -> PyResult<()> {
    if plots.is_empty() {
        return Ok(());
    }
    let extra: Vec<(&str, PathBuf)> = plots.iter().map(|p| ("plot", PathBuf::from(p))).collect();
    let mut report = RunReport::from_path(report_path).map_err(to_py_err)?;
    report
        .append_outputs(&extra, output_dir)
        .map_err(to_py_err)?;
    report.write(report_path).map_err(to_py_err)
}
