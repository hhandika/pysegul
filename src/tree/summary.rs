//! Build consensus and summary trees.

use std::path::PathBuf;

use pyo3::{prelude::*, types::PyDict};
use segul_core::{
    core::tree::summary::{TreeSummarization, TreeSummaryOptions},
    parser::tree::TreeFmt,
};

use super::{
    TREE_INPUT_FMT_ERR, TREE_OUTPUT_FMT_ERR, find_trees, parse_burnin, rooted_mode, rooting_method,
    write_options,
};
use crate::common::{
    ChecksumOptions, output_dict, parse, parse_checksum, path_str, report_context, to_paths,
    to_py_err,
};

const METHOD_ERR: &str =
    "Invalid summary method. Valid options: 'mcc', 'mrc', 'mre', 'strict', 'map', 'target'";
const SCORING_ERR: &str = "Invalid MCC scoring. Valid options: 'log-product', 'sum'";
const LENGTHS_ERR: &str =
    "Invalid branch lengths. Valid options: 'mean', 'median', 'ca', 'keep', 'none'";
const SUPPORT_FMT_ERR: &str = "Invalid support format. Valid options: 'proportion', 'percent'";
const PLACEMENT_ERR: &str =
    "Invalid support placement. Valid options: 'auto', 'annotation', 'label', 'both'";

/// Summarize a set of trees, such as a posterior or bootstrap trees, into one tree.
///
/// input_fmt: 'auto', 'newick', 'enewick', 'nexus', 'phyloxml', or 'nexml'.
/// output_path: Output directory.
/// method: 'mcc' for maximum clade credibility, 'mrc' for majority rule,
///     'mre' for extended majority rule, 'strict', 'map', or 'target'.
/// target: Tree file to annotate with the 'target' method.
/// burnin: Trees to discard in each file, as a count, a fraction, or e.g. '10%'.
/// min_clade_prob: Minimum clade frequency for 'mrc' (default 0.5) or 'mre' (default 0).
/// rooted: Whether the trees are rooted. Detected by default.
/// mcc_scoring: 'log-product' or 'sum'.
/// branch_lengths: 'mean', 'median', 'ca' for common ancestor heights, 'keep', or 'none'.
/// support_format: 'proportion' or 'percent'.
/// support_placement: 'auto', 'annotation', 'label', or 'both'.
/// hpd: Level of the HPD intervals, or 0 to skip them.
/// summarize_annotations: Summarize the annotations of the input trees.
/// allow_partial_taxa: Allow trees with different taxa.
/// outgroup: Taxa to root the summary tree with.
/// midpoint: Root the summary tree at its midpoint.
/// output_fmt: 'newick', 'enewick', 'nexus', 'phyloxml', or 'nexml'.
/// translate: Write a TRANSLATE block in NEXUS trees.
/// strip_annotations: Leave out annotations and comments.
/// gzip: Compress the output tree.
/// output_prefix: Name of the output files.
///
/// The run methods return a dict of output paths: 'tree', 'clades',
/// 'topologies', and 'report'.
#[pyclass]
pub(crate) struct TreeSummary {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: TreeFmt,
    output_path: PathBuf,
    options: TreeSummaryOptions,
    output_prefix: Option<String>,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl TreeSummary {
    #[new]
    #[pyo3(signature = (
        input_fmt,
        output_path,
        method="mcc",
        target=None,
        burnin=None,
        min_clade_prob=None,
        rooted=None,
        mcc_scoring="log-product",
        branch_lengths="mean",
        support_format="proportion",
        support_placement="auto",
        hpd=0.95,
        summarize_annotations=true,
        allow_partial_taxa=false,
        outgroup=None,
        midpoint=false,
        output_fmt="newick",
        translate=true,
        strip_annotations=false,
        gzip=false,
        output_prefix=None,
        checksum=None,
        checksum_algorithm=None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        input_fmt: &str,
        output_path: &str,
        method: &str,
        target: Option<String>,
        burnin: Option<&Bound<'_, PyAny>>,
        min_clade_prob: Option<f64>,
        rooted: Option<bool>,
        mcc_scoring: &str,
        branch_lengths: &str,
        support_format: &str,
        support_placement: &str,
        hpd: f64,
        summarize_annotations: bool,
        allow_partial_taxa: bool,
        outgroup: Option<Vec<String>>,
        midpoint: bool,
        output_fmt: &str,
        translate: bool,
        strip_annotations: bool,
        gzip: bool,
        output_prefix: Option<String>,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        let options = TreeSummaryOptions {
            method: parse(method, METHOD_ERR)?,
            target_tree: target.map(PathBuf::from),
            burnin: parse_burnin(burnin)?,
            min_clade_prob,
            rooted_mode: rooted_mode(rooted),
            mcc_scoring: parse(mcc_scoring, SCORING_ERR)?,
            branch_lengths: parse(branch_lengths, LENGTHS_ERR)?,
            support_format: parse(support_format, SUPPORT_FMT_ERR)?,
            support_placement: parse(support_placement, PLACEMENT_ERR)?,
            hpd_level: hpd,
            summarize_annotations,
            allow_partial_taxa,
            rooting: rooting_method(outgroup, midpoint)?,
            output_fmt: parse(output_fmt, TREE_OUTPUT_FMT_ERR)?,
            write_opts: write_options(translate, strip_annotations, gzip),
        };
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, TREE_INPUT_FMT_ERR)?,
            output_path: PathBuf::from(output_path),
            options,
            output_prefix,
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Summarize the trees in the given files.
    fn from_files<'py>(
        &mut self,
        py: Python<'py>,
        input_files: Vec<String>,
    ) -> PyResult<Bound<'py, PyDict>> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.summarize(py)
    }

    /// Summarize the trees of every tree file in a directory.
    fn from_dir<'py>(&mut self, py: Python<'py>, input_dir: &str) -> PyResult<Bound<'py, PyDict>> {
        let dir = PathBuf::from(input_dir);
        self.input_files = find_trees(&dir, &self.input_fmt)?;
        self.input_dir = Some(dir);
        self.summarize(py)
    }
}

impl TreeSummary {
    fn summarize<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let (files, _) = TreeSummarization::new(&self.input_fmt, self.options.clone())
            .with_report_context(report_context(self.checksum, self.input_dir.as_deref()))
            .summarize_with_report(
                &self.input_files,
                &self.output_path,
                self.output_prefix.as_deref(),
            )
            .map_err(to_py_err)?;
        let outputs = output_dict(
            py,
            &[
                ("tree", Some(&files.tree_file)),
                ("clades", Some(&files.clade_summary)),
                ("topologies", files.topology_summary.as_deref()),
                ("report", files.report.as_deref()),
            ],
        )?;
        self.last_report = files.report;
        Ok(outputs)
    }
}
