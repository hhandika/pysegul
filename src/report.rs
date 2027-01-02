//! Load, verify, replay, and export unified `report.json` and workflow files.

use std::path::Path;

use pyo3::{exceptions::PyValueError, prelude::*, types::PyModule};
use segul_core::report::{
    FrontendInfo, RunReport,
    methods::{MethodsFormat, render_methods_from_path},
    rerun::{RerunOptions, rerun_report, rerun_workflow},
    verify::{VerifyScope, verify_report as core_verify_report},
    workflow::WorkflowRecipe,
};
use segul_core::stats::{
    align_report::AlignReport,
    contig_report::ContigReport,
    distance_report::DistanceReport,
    fastq::{
        qc::{QcCheck, effective_profile, overall_status, pair_qc_checks, qc_checks_with_profile},
        report::ReadReport,
    },
};
use serde::Serialize;
use serde_json::{Value, json};

use crate::common::{parse, parse_checksum_options, to_paths, to_py_err};

const QC_PROFILE_ERR: &str =
    "Invalid QC profile. Valid options: 'auto', 'short-wgs', 'amplicon', 'long-ont', 'long-hifi'";
const SCOPE_ERR: &str = "Invalid verification scope. Valid options: 'all', 'inputs', 'outputs'";
const METHODS_FMT_ERR: &str = "Invalid methods format. Valid options: 'markdown', 'text'";

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(load_align_report, m)?)?;
    m.add_function(wrap_pyfunction!(load_contig_report, m)?)?;
    m.add_function(wrap_pyfunction!(load_distance_report, m)?)?;
    m.add_function(wrap_pyfunction!(load_read_report, m)?)?;
    m.add_function(wrap_pyfunction!(load_report, m)?)?;
    m.add_function(wrap_pyfunction!(verify_report, m)?)?;
    m.add_function(wrap_pyfunction!(run_report, m)?)?;
    m.add_function(wrap_pyfunction!(run_workflow, m)?)?;
    m.add_function(wrap_pyfunction!(export_workflow, m)?)?;
    m.add_function(wrap_pyfunction!(export_methods, m)?)?;
    Ok(())
}

/// Load an alignment summary report (`alignment-report.json`) as a dict.
#[pyfunction]
fn load_align_report(py: Python<'_>, path: &str) -> PyResult<Py<PyAny>> {
    let report = AlignReport::from_path(Path::new(path)).map_err(to_py_err)?;
    to_py(py, &report)
}

/// Load a contig summary report (`contig-report.json`) as a dict.
#[pyfunction]
fn load_contig_report(py: Python<'_>, path: &str) -> PyResult<Py<PyAny>> {
    let report = ContigReport::from_path(Path::new(path)).map_err(to_py_err)?;
    to_py(py, &report)
}

/// Load a genetic distance report (`distance-report.json`) as a dict.
#[pyfunction]
fn load_distance_report(py: Python<'_>, path: &str) -> PyResult<Py<PyAny>> {
    let report = DistanceReport::from_path(Path::new(path)).map_err(to_py_err)?;
    to_py(py, &report)
}

/// Load a read summary report (`read-report.json`, complete mode) as a dict.
/// Each sample also has `qc`, the read quality checks, `qc_status`,
/// the worst status among them ('Pass', 'Warn', or 'Fail'), and `qc_profile`.
/// Matched R1/R2 pairs in `pairs` also include `qc` and `qc_status`.
#[pyfunction]
#[pyo3(signature = (path, qc_profile=None))]
fn load_read_report(py: Python<'_>, path: &str, qc_profile: Option<&str>) -> PyResult<Py<PyAny>> {
    let report = ReadReport::from_path(Path::new(path)).map_err(to_py_err)?;
    let profile = match qc_profile {
        Some(raw) => parse(raw, QC_PROFILE_ERR)?,
        None => report.qc_profile,
    };
    let mut value = serde_json::to_value(&report).map_err(to_py_err)?;
    if let Some(samples) = value["samples"].as_array_mut() {
        for (sample, sample_report) in samples.iter_mut().zip(&report.samples) {
            let checks = qc_checks_with_profile(sample_report, profile);
            sample["qc"] = Value::Array(checks_to_json(&checks));
            sample["qc_status"] = json!(overall_status(&checks).label());
            sample["qc_profile"] = json!(effective_profile(sample_report, profile).to_string());
        }
    }
    if let Some(pairs) = value["pairs"].as_array_mut() {
        for (pair, pair_report) in pairs.iter_mut().zip(&report.pairs) {
            let checks = pair_qc_checks(pair_report);
            pair["qc"] = Value::Array(checks_to_json(&checks));
            pair["qc_status"] = json!(overall_status(&checks).label());
        }
    }
    to_py(py, &value)
}

/// Load a unified `report.json` file as a dict.
#[pyfunction]
fn load_report(py: Python<'_>, path: &str) -> PyResult<Py<PyAny>> {
    let report = RunReport::from_path(Path::new(path)).map_err(to_py_err)?;
    to_py(py, &report)
}

/// Verify checksums and file sizes recorded in a `report.json`.
///
/// scope: 'all', 'inputs', or 'outputs'.
/// input_dir: Override base directory for input files when the report moved.
/// output_dir: Override output directory for output files when moved.
#[pyfunction]
#[pyo3(signature = (path, scope="all", input_dir=None, output_dir=None))]
fn verify_report(
    py: Python<'_>,
    path: &str,
    scope: &str,
    input_dir: Option<&str>,
    output_dir: Option<&str>,
) -> PyResult<Py<PyAny>> {
    let scope = match scope.to_ascii_lowercase().as_str() {
        "all" => VerifyScope::All,
        "inputs" => VerifyScope::Inputs,
        "outputs" => VerifyScope::Outputs,
        _ => {
            return Err(PyValueError::new_err(format!(
                "{} Got '{}'.",
                SCOPE_ERR, scope
            )));
        }
    };
    let result = core_verify_report(
        Path::new(path),
        input_dir.map(Path::new),
        output_dir.map(Path::new),
        scope,
    )
    .map_err(to_py_err)?;
    to_py(py, &result)
}

/// Replay a `report.json` task into `output_dir`, returning the new report dict.
/// Also draws figures exported from SEGUI, and repeats edits saved from its
/// viewers. Edits need the file they were made to; set it with `input` when
/// it was replaced or moved.
#[pyfunction]
#[pyo3(signature = (path, output_dir, input_dir=None, checksum=None, verify_inputs=true, input=None, checksum_algorithm=None))]
#[allow(clippy::too_many_arguments)]
fn run_report(
    py: Python<'_>,
    path: &str,
    output_dir: &str,
    input_dir: Option<&str>,
    checksum: Option<&str>,
    verify_inputs: bool,
    input: Option<&str>,
    checksum_algorithm: Option<&str>,
) -> PyResult<Py<PyAny>> {
    let (checksum_mode, checksum_algorithm) = parse_checksum_options(checksum, checksum_algorithm)?;
    let opts = RerunOptions {
        input_base: input_dir.map(|p| Path::new(p).to_path_buf()),
        output_dir: Some(Path::new(output_dir).to_path_buf()),
        input_file: input.map(|p| Path::new(p).to_path_buf()),
        verify_inputs,
        checksum_mode,
        checksum_algorithm,
        frontend: FrontendInfo::python(env!("CARGO_PKG_VERSION")),
        ..Default::default()
    };
    let report = rerun_report(Path::new(path), &opts).map_err(to_py_err)?;
    to_py(py, &report)
}

/// Replay a multi-step `segul-workflow.json` recipe into `output_dir`.
#[pyfunction]
#[pyo3(signature = (path, output_dir, input_dir=None, checksum=None, verify_inputs=true, checksum_algorithm=None))]
fn run_workflow(
    py: Python<'_>,
    path: &str,
    output_dir: &str,
    input_dir: Option<&str>,
    checksum: Option<&str>,
    verify_inputs: bool,
    checksum_algorithm: Option<&str>,
) -> PyResult<Py<PyAny>> {
    let (checksum_mode, checksum_algorithm) = parse_checksum_options(checksum, checksum_algorithm)?;
    let opts = RerunOptions {
        input_base: input_dir.map(|p| Path::new(p).to_path_buf()),
        output_dir: Some(Path::new(output_dir).to_path_buf()),
        verify_inputs,
        checksum_mode,
        checksum_algorithm,
        frontend: FrontendInfo::python(env!("CARGO_PKG_VERSION")),
        ..Default::default()
    };
    let reports = rerun_workflow(Path::new(path), &opts).map_err(to_py_err)?;
    to_py(py, &reports)
}

/// Export a multi-step `segul-workflow.json` from one leaf report (walking
/// `parent_reports`) or from an explicit ordered list of `report.json` paths.
#[pyfunction]
#[pyo3(signature = (report_paths, output_path, name=None))]
fn export_workflow(
    py: Python<'_>,
    report_paths: Vec<String>,
    output_path: &str,
    name: Option<&str>,
) -> PyResult<Py<PyAny>> {
    if report_paths.is_empty() {
        return Err(PyValueError::new_err(
            "At least one report.json path is required.",
        ));
    }
    let recipe = if report_paths.len() == 1 {
        WorkflowRecipe::from_report_chain(Path::new(&report_paths[0]), name).map_err(to_py_err)?
    } else {
        let paths = to_paths(report_paths);
        WorkflowRecipe::from_report_paths(&paths, name).map_err(to_py_err)?
    };
    recipe.write(Path::new(output_path)).map_err(to_py_err)?;
    to_py(py, &recipe)
}

/// Render publication-ready Methods text ('markdown' or 'text') from `report_path`.
#[pyfunction]
#[pyo3(signature = (report_path, format="markdown", include_chain=true, output_path=None))]
fn export_methods(
    report_path: &str,
    format: &str,
    include_chain: bool,
    output_path: Option<&str>,
) -> PyResult<String> {
    let fmt: MethodsFormat = parse(format, METHODS_FMT_ERR)?;
    let rendered =
        render_methods_from_path(Path::new(report_path), include_chain, fmt).map_err(to_py_err)?;
    if let Some(out) = output_path {
        let out_path = Path::new(out);
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(to_py_err)?;
        }
        std::fs::write(out_path, &rendered).map_err(to_py_err)?;
    }
    Ok(rendered)
}

fn checks_to_json(checks: &[QcCheck]) -> Vec<Value> {
    checks
        .iter()
        .map(|check| {
            json!({
                "name": check.name,
                "value": check.value,
                "unit": check.rule.unit,
                "status": check.status.label(),
                "description": check.rule.description,
            })
        })
        .collect()
}

// Round trip through Python's json module, so the result holds only
// plain dicts, lists, and numbers.
fn to_py<T: Serialize>(py: Python<'_>, report: &T) -> PyResult<Py<PyAny>> {
    let text = serde_json::to_string(report).map_err(to_py_err)?;
    let json = PyModule::import(py, "json")?;
    Ok(json.call_method1("loads", (text,))?.unbind())
}
