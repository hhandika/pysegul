//! Infer phylogenetic trees from sequence alignments.

use std::path::PathBuf;

use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use segul_core::{
    core::tree::estimate::{ParsimonyOptions, TreeEstimateOptions, TreeEstimation, TreeMethod},
    helper::{
        finder::SeqFileFinder,
        types::{DataType, InputFmt},
    },
    stats::distance::DistanceModel,
};

use super::{TREE_OUTPUT_FMT_ERR, rooting_method, write_options};
use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, output_dict, parse, parse_checksum,
    path_str, report_context, to_paths, to_py_err,
};

const METHOD_ERR: &str = "Invalid tree method. Valid options: 'nj', 'bionj', 'mp'";
const MODEL_ERR: &str =
    "Invalid distance model. Valid options: 'p', 'jc69', 'k2p', 'tn93', 'poisson'";
const SEARCH_ERR: &str = "Invalid parsimony search. Valid options: 'auto', 'exact', 'heuristic'";
const SWAP_ERR: &str = "Invalid branch swapping. Valid options: 'none', 'nni', 'spr', 'tbr'";
const GAP_MODE_ERR: &str = "Invalid gap mode. Valid options: 'missing', 'fifth'";
const MP_LENGTHS_ERR: &str =
    "Invalid parsimony branch lengths. Valid options: 'acctran', 'deltran', 'none'";

/// Infer a tree for each alignment.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna' or 'aa'.
/// output_path: Output directory.
/// method: 'nj', 'bionj', or 'mp' for maximum parsimony.
/// model: Distance model, unused by 'mp'. 'p', 'jc69', 'k2p', 'tn93' for DNA.
///     'p', 'jc69', 'poisson' for amino acids.
/// output_fmt: 'newick', 'nexus', 'phyloxml', or 'nexml'.
/// bootstrap: Number of bootstrap replicates.
/// seed: Random seed for bootstrapping and parsimony search.
/// outgroup: Taxa to root the tree with.
/// midpoint: Root the tree at its midpoint.
/// search: Parsimony search. 'auto', 'exact', or 'heuristic'.
/// swap: Branch swapping in heuristic search. 'none', 'nni', 'spr', or 'tbr'.
/// replicates: Random addition replicates in heuristic search.
/// gap_mode: Gaps in parsimony. 'missing' or 'fifth' for a fifth state.
/// mp_branch_lengths: 'acctran', 'deltran', or 'none'.
/// single_file: Write all trees to one file.
/// translate: Write a TRANSLATE block in NEXUS trees.
/// gzip: Compress the output trees.
/// output_prefix: Name of the output files.
///
/// The run methods return a dict of output paths: 'summary', 'trees' (a list),
/// and 'report'.
#[pyclass]
pub(crate) struct TreeInference {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_path: PathBuf,
    options: TreeEstimateOptions,
    output_prefix: Option<String>,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl TreeInference {
    #[new]
    #[pyo3(signature = (
        input_fmt,
        datatype,
        output_path,
        method="nj",
        model="jc69",
        output_fmt="newick",
        bootstrap=0,
        seed=42,
        outgroup=None,
        midpoint=false,
        search="auto",
        swap="tbr",
        replicates=10,
        gap_mode="missing",
        mp_branch_lengths="acctran",
        single_file=false,
        translate=true,
        gzip=false,
        output_prefix=None,
        checksum=None,
        checksum_algorithm=None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_path: &str,
        method: &str,
        model: &str,
        output_fmt: &str,
        bootstrap: usize,
        seed: u64,
        outgroup: Option<Vec<String>>,
        midpoint: bool,
        search: &str,
        swap: &str,
        replicates: usize,
        gap_mode: &str,
        mp_branch_lengths: &str,
        single_file: bool,
        translate: bool,
        gzip: bool,
        output_prefix: Option<String>,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        let datatype: DataType = parse(datatype, SEQ_DATA_TYPE_ERR)?;
        let method: TreeMethod = parse(method, METHOD_ERR)?;
        let model: DistanceModel = parse(model, MODEL_ERR)?;
        if method.is_distance() && !model.is_valid_for(&datatype) {
            return Err(PyValueError::new_err(format!(
                "The {} model is not valid for {} data. \
                Use p, jc69, k2p, or tn93 for DNA, and p, jc69, or poisson for amino acid.",
                model, datatype
            )));
        }
        if replicates == 0 {
            return Err(PyValueError::new_err("`replicates` must be at least 1."));
        }
        let options = TreeEstimateOptions {
            method,
            model,
            parsimony: ParsimonyOptions {
                search: parse(search, SEARCH_ERR)?,
                swap: parse(swap, SWAP_ERR)?,
                replicates,
                gap_mode: parse(gap_mode, GAP_MODE_ERR)?,
                branch_lengths: parse(mp_branch_lengths, MP_LENGTHS_ERR)?,
                seed,
            },
            bootstrap,
            seed,
            rooting: rooting_method(outgroup, midpoint)?,
            output_fmt: parse(output_fmt, TREE_OUTPUT_FMT_ERR)?,
            single_file,
            write_opts: write_options(translate, false, gzip),
        };
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, SEQ_INPUT_FMT_ERR)?,
            datatype,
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

    /// Infer trees from the given alignment files.
    fn from_files<'py>(
        &mut self,
        py: Python<'py>,
        input_files: Vec<String>,
    ) -> PyResult<Bound<'py, PyDict>> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.infer(py)
    }

    /// Infer trees from the alignment files in a directory.
    fn from_dir<'py>(&mut self, py: Python<'py>, input_dir: &str) -> PyResult<Bound<'py, PyDict>> {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
        self.infer(py)
    }
}

impl TreeInference {
    fn infer<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let (files, _) = TreeEstimation::new(&self.input_fmt, &self.datatype, self.options.clone())
            .with_report_context(report_context(self.checksum, self.input_dir.as_deref()))
            .estimate_with_report(
                &self.input_files,
                &self.output_path,
                self.output_prefix.as_deref(),
            )
            .map_err(to_py_err)?;
        let outputs = output_dict(
            py,
            &[
                ("summary", Some(&files.summary)),
                ("report", files.report.as_deref()),
            ],
        )?;
        let trees: Vec<String> = files.tree_files.iter().map(|p| path_str(p)).collect();
        outputs.set_item("trees", trees)?;
        self.last_report = files.report;
        Ok(outputs)
    }
}
