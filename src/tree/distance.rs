//! Compute pairwise distances between phylogenetic trees.

use std::path::{Path, PathBuf};

use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use segul_core::{
    core::tree::{
        distance::{TreeDistance as Distance, TreeDistanceOptions, parse_metric_selection},
        summary::TreeSubsample,
    },
    parser::tree::TreeFmt,
    plot::tree::plot_tree_distance,
};

use super::{TREE_INPUT_FMT_ERR, find_trees, parse_burnin, rooted_mode};
use crate::common::{
    ChecksumOptions, append_plots_to_report, output_dict, parse, parse_checksum, path_str,
    report_context, to_paths, to_py_err,
};
use crate::plot::{PlotOptions, write_plots};

const TRIANGLE_ERR: &str = "Invalid matrix triangle. Valid options: 'full', 'lower', 'upper'";
const DIAGONAL_ERR: &str = "Invalid matrix diagonal. Valid options: 'zero', 'blank', 'na'";

/// Compute distances between trees.
///
/// input_fmt: 'auto', 'newick', 'enewick', 'nexus', 'phyloxml', or 'nexml'.
/// output_path: Output directory.
/// metric: 'rf' for Robinson-Foulds, 'nrf' for normalized RF, 'wrf' for weighted RF,
///     'kf' for branch score, 'all', or several separated by commas.
/// target: Compare every tree against the tree in this file.
/// against: Compare the trees against those in this file or directory.
/// burnin: Trees to discard in each file, as a count, a fraction, or e.g. '10%'.
/// thin: Keep every n-th tree of each file.
/// sample: Keep this many evenly spaced trees of each file.
/// rooted: Whether the trees are rooted. Detected by default.
/// allow_partial_taxa: Compare trees with different taxa on the taxa they share.
/// triangle: Part of the matrix to write. 'full', 'lower', 'upper'.
/// diagonal: Matrix diagonal values. 'zero', 'blank', 'na'.
/// long_format: Also write a long-format table with one row per pair.
/// output_prefix: Name of the output files.
/// plot: Chart options. Writes charts when set.
///
/// The run methods return a dict of output paths: 'summary', 'matrices'
/// (a dict of metric to path), 'target', 'pairwise_long', 'report',
/// and 'plots' (a list).
#[pyclass]
pub(crate) struct TreeDistance {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: TreeFmt,
    output_path: PathBuf,
    options: TreeDistanceOptions,
    output_prefix: Option<String>,
    plot: Option<PlotOptions>,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl TreeDistance {
    #[new]
    #[pyo3(signature = (
        input_fmt,
        output_path,
        metric="rf",
        target=None,
        against=None,
        burnin=None,
        thin=None,
        sample=None,
        rooted=None,
        allow_partial_taxa=false,
        triangle="full",
        diagonal="zero",
        long_format=false,
        output_prefix=None,
        plot=None,
        checksum=None,
        checksum_algorithm=None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        input_fmt: &str,
        output_path: &str,
        metric: &str,
        target: Option<String>,
        against: Option<&str>,
        burnin: Option<&Bound<'_, PyAny>>,
        thin: Option<usize>,
        sample: Option<usize>,
        rooted: Option<bool>,
        allow_partial_taxa: bool,
        triangle: &str,
        diagonal: &str,
        long_format: bool,
        output_prefix: Option<String>,
        plot: Option<PlotOptions>,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        if target.is_some() && against.is_some() {
            return Err(PyValueError::new_err(
                "Use either `target` or `against`, not both.",
            ));
        }
        let input_fmt: TreeFmt = parse(input_fmt, TREE_INPUT_FMT_ERR)?;
        let options = TreeDistanceOptions {
            metrics: parse_metric_selection(metric).map_err(to_py_err)?,
            target_tree: target.map(PathBuf::from),
            against_paths: against
                .map(|path| find_against(Path::new(path), &input_fmt))
                .transpose()?
                .unwrap_or_default(),
            burnin: parse_burnin(burnin)?,
            subsample: parse_subsample(thin, sample)?,
            rooted_mode: rooted_mode(rooted),
            allow_partial_taxa,
            triangle: parse(triangle, TRIANGLE_ERR)?,
            diagonal: parse(diagonal, DIAGONAL_ERR)?,
            long_format,
        };
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt,
            output_path: PathBuf::from(output_path),
            options,
            output_prefix,
            plot,
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Compute distances between the trees in the given files.
    fn from_files<'py>(
        &mut self,
        py: Python<'py>,
        input_files: Vec<String>,
    ) -> PyResult<Bound<'py, PyDict>> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.compute(py)
    }

    /// Compute distances between the trees of every tree file in a directory.
    fn from_dir<'py>(&mut self, py: Python<'py>, input_dir: &str) -> PyResult<Bound<'py, PyDict>> {
        let dir = PathBuf::from(input_dir);
        self.input_files = find_trees(&dir, &self.input_fmt)?;
        self.input_dir = Some(dir);
        self.compute(py)
    }
}

impl TreeDistance {
    fn compute<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let prefix = self.output_prefix.as_deref();
        let (files, _) = Distance::new(&self.input_fmt, self.options.clone())
            .with_report_context(report_context(self.checksum, self.input_dir.as_deref()))
            .compute_with_report(&self.input_files, &self.output_path, prefix)
            .map_err(to_py_err)?;
        let plots = write_plots(self.plot.as_ref(), &self.output_path, prefix, |writer| {
            plot_tree_distance(&files, writer)
        })?;
        if let Some(report) = &files.report {
            append_plots_to_report(report, &self.output_path, &plots)?;
        }
        let outputs = output_dict(
            py,
            &[
                ("summary", Some(&files.summary)),
                ("target", files.target_table.as_deref()),
                ("pairwise_long", files.pairwise_long.as_deref()),
                ("report", files.report.as_deref()),
            ],
        )?;
        let matrices = PyDict::new(py);
        for (metric, path) in &files.matrices {
            matrices.set_item(metric.canonical_str(), path_str(path))?;
        }
        outputs.set_item("matrices", matrices)?;
        outputs.set_item("plots", plots)?;
        self.last_report = files.report;
        Ok(outputs)
    }
}

/// Tree files to compare against, from a file or a directory.
fn find_against(path: &Path, input_fmt: &TreeFmt) -> PyResult<Vec<PathBuf>> {
    if path.is_dir() {
        find_trees(path, input_fmt)
    } else if path.is_file() {
        Ok(vec![path.to_path_buf()])
    } else {
        Err(PyValueError::new_err(format!(
            "Comparison path not found: {}",
            path.display()
        )))
    }
}

fn parse_subsample(thin: Option<usize>, sample: Option<usize>) -> PyResult<TreeSubsample> {
    match (thin, sample) {
        (Some(_), Some(_)) => Err(PyValueError::new_err(
            "Use either `thin` or `sample`, not both.",
        )),
        (Some(0), _) | (_, Some(0)) => Err(PyValueError::new_err(
            "`thin` and `sample` must be at least 1.",
        )),
        (Some(n), None) => Ok(TreeSubsample::Every(n)),
        (None, Some(n)) => Ok(TreeSubsample::Count(n)),
        (None, None) => Ok(TreeSubsample::None),
    }
}
