//! Collapse weakly supported branches into polytomies.

use std::path::PathBuf;

use pyo3::{exceptions::PyValueError, prelude::*};
use segul_core::{
    core::tree::collapse::{CollapseRule, TreeCollapse as Collapse},
    parser::tree::{TreeFmt, TreeOutputFmt},
    writer::tree::TreeWriteOptions,
};

use super::{TREE_INPUT_FMT_ERR, TREE_OUTPUT_FMT_ERR, find_trees, write_options};
use crate::common::{
    ChecksumOptions, parse, parse_checksum, path_str, report_context, to_paths, to_py_err,
};

/// Collapse weakly supported branches into polytomies.
///
/// input_fmt: 'auto', 'newick', 'enewick', 'nexus', 'phyloxml', or 'nexml'.
/// output_path: Output directory.
/// cutoff: Collapse branches with support below this value, e.g. 70 or 0.95.
/// output_fmt: 'newick', 'enewick', 'nexus', 'phyloxml', or 'nexml'.
/// support_value: Value to compare in labels such as 82.1/99, e.g. 'SH-aLRT'.
///     Defaults to UFboot or the first value.
/// translate: Write a TRANSLATE block in NEXUS trees.
/// strip_annotations: Leave out annotations and comments.
/// gzip: Compress the output trees.
#[pyclass]
pub(crate) struct TreeCollapse {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: TreeFmt,
    output_path: PathBuf,
    output_fmt: TreeOutputFmt,
    rule: CollapseRule,
    write_opts: TreeWriteOptions,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl TreeCollapse {
    #[new]
    #[pyo3(signature = (
        input_fmt,
        output_path,
        cutoff,
        output_fmt="newick",
        support_value=None,
        translate=true,
        strip_annotations=false,
        gzip=false,
        checksum=None,
        checksum_algorithm=None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        input_fmt: &str,
        output_path: &str,
        cutoff: f64,
        output_fmt: &str,
        support_value: Option<&str>,
        translate: bool,
        strip_annotations: bool,
        gzip: bool,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        if !cutoff.is_finite() || cutoff < 0.0 {
            return Err(PyValueError::new_err(format!(
                "Invalid support cutoff. Got '{}'.",
                cutoff
            )));
        }
        let mut rule = CollapseRule::new(cutoff);
        if let Some(name) = support_value {
            rule = rule.with_part_name(name);
        }
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, TREE_INPUT_FMT_ERR)?,
            output_path: PathBuf::from(output_path),
            output_fmt: parse(output_fmt, TREE_OUTPUT_FMT_ERR)?,
            rule,
            write_opts: write_options(translate, strip_annotations, gzip),
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Collapse branches in the given tree files.
    fn from_files(&mut self, input_files: Vec<String>) -> PyResult<()> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.collapse()
    }

    /// Collapse branches in the tree files of a directory.
    fn from_dir(&mut self, input_dir: &str) -> PyResult<()> {
        let dir = PathBuf::from(input_dir);
        self.input_files = find_trees(&dir, &self.input_fmt)?;
        self.input_dir = Some(dir);
        self.collapse()
    }
}

impl TreeCollapse {
    fn collapse(&mut self) -> PyResult<()> {
        let written = Collapse::new(
            &self.input_fmt,
            &self.output_fmt,
            &self.output_path,
            &self.rule,
        )
        .with_write_options(self.write_opts.clone())
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()))
        .collapse_with_report(&self.input_files)
        .map_err(to_py_err)?;
        self.last_report = Some(written.path);
        Ok(())
    }
}
