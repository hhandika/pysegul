//! Load the JSON reports written by the summary classes into Python dicts.

use std::path::Path;

use pyo3::{prelude::*, types::PyModule};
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

use crate::common::{parse, to_py_err};

const QC_PROFILE_ERR: &str =
    "Invalid QC profile. Valid options: 'auto', 'short-wgs', 'amplicon', 'long-ont', 'long-hifi'";

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(load_align_report, m)?)?;
    m.add_function(wrap_pyfunction!(load_contig_report, m)?)?;
    m.add_function(wrap_pyfunction!(load_distance_report, m)?)?;
    m.add_function(wrap_pyfunction!(load_read_report, m)?)?;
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
