//! Shared error messages and conversions between Python and segul-core.

use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use segul_core::{
    helper::types::OutputFmt,
    report::{ChecksumAlgorithm, ChecksumMode, FrontendInfo, ReportContext, RunReport},
};

pub const CHECKSUM_ERR: &str =
    "Invalid checksum mode. Valid options: 'none', 'outputs', 'inputs', 'all'";

pub const CHECKSUM_ALGORITHM_ERR: &str =
    "Invalid checksum algorithm. Valid options: 'sha256', 'blake3'";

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

/// Files to record checksums of, and how to compute them.
#[derive(Clone, Copy)]
pub struct ChecksumOptions {
    pub mode: ChecksumMode,
    pub algorithm: ChecksumAlgorithm,
}

impl ChecksumOptions {
    /// Defaults from `SEGUL_CHECKSUM` and `SEGUL_CHECKSUM_ALGORITHM`.
    pub fn from_env() -> Self {
        Self {
            mode: ChecksumMode::from_env(),
            algorithm: ChecksumAlgorithm::from_env(),
        }
    }
}

/// Parse optional checksum settings, falling back to the environment.
pub fn parse_checksum(mode: Option<&str>, algorithm: Option<&str>) -> PyResult<ChecksumOptions> {
    let (mode, algorithm) = parse_checksum_options(mode, algorithm)?;
    Ok(ChecksumOptions {
        mode: ChecksumMode::resolve(mode),
        algorithm: ChecksumAlgorithm::resolve(algorithm),
    })
}

/// Parse checksum settings, keeping those not given as `None`.
pub fn parse_checksum_options(
    mode: Option<&str>,
    algorithm: Option<&str>,
) -> PyResult<(Option<ChecksumMode>, Option<ChecksumAlgorithm>)> {
    Ok((
        mode.map(|raw| parse(raw, CHECKSUM_ERR)).transpose()?,
        algorithm
            .map(|raw| parse(raw, CHECKSUM_ALGORITHM_ERR))
            .transpose()?,
    ))
}

/// Build a [`ReportContext`] attributing the run to `pysegul`.
pub fn report_context(checksum: ChecksumOptions, input_dir: Option<&Path>) -> ReportContext {
    ReportContext::new(
        FrontendInfo::python(env!("CARGO_PKG_VERSION")),
        checksum.mode,
    )
    .with_checksum_algorithm(checksum.algorithm)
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
