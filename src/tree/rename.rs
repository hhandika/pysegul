//! Rename tip labels in tree files.

use std::path::PathBuf;

use pyo3::prelude::*;
use segul_core::{
    core::tree::rename::{TipRename, TreeRenameParameters, TreeRenaming as Renaming},
    parser::{
        delimited,
        tree::{ParseOptions, TreeFmt, TreeOutputFmt},
    },
    writer::tree::TreeWriteOptions,
};

use super::{TREE_INPUT_FMT_ERR, TREE_OUTPUT_FMT_ERR, find_trees, write_options};
use crate::common::{
    ChecksumOptions, parse, parse_checksum, path_str, report_context, to_paths, to_py_err,
};

/// Old and new names listed by a dry run.
type RenamedTips = Option<Vec<(String, String)>>;

/// Rename tree tips. Set the input with `input_files` or `input_dir`,
/// then call a renaming method.
///
/// input_fmt: 'auto', 'newick', 'enewick', 'nexus', 'phyloxml', or 'nexml'.
/// output_path: Output directory.
/// output_fmt: 'newick', 'enewick', 'nexus', 'phyloxml', or 'nexml'.
/// dry_run: Return the (old name, new name) pairs without writing any files.
/// translate: Write a TRANSLATE block in NEXUS trees.
/// strip_annotations: Leave out annotations and comments.
/// gzip: Compress the output trees.
#[pyclass]
pub(crate) struct TreeRenaming {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: TreeFmt,
    output_path: PathBuf,
    output_fmt: TreeOutputFmt,
    dry_run: bool,
    write_opts: TreeWriteOptions,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl TreeRenaming {
    #[new]
    #[pyo3(signature = (
        input_fmt,
        output_path,
        output_fmt="newick",
        dry_run=false,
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
        output_fmt: &str,
        dry_run: bool,
        translate: bool,
        strip_annotations: bool,
        gzip: bool,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, TREE_INPUT_FMT_ERR)?,
            output_path: PathBuf::from(output_path),
            output_fmt: parse(output_fmt, TREE_OUTPUT_FMT_ERR)?,
            dry_run,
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

    /// Input tree files.
    #[setter(input_files)]
    fn set_input_files(&mut self, input_files: Vec<String>) {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
    }

    /// Directory of input tree files.
    #[setter(input_dir)]
    fn set_input_dir(&mut self, input_dir: &str) -> PyResult<()> {
        let dir = PathBuf::from(input_dir);
        self.input_files = find_trees(&dir, &self.input_fmt)?;
        self.input_dir = Some(dir);
        Ok(())
    }

    /// Replace names using a list of (old name, new name) pairs.
    fn replace_id(&mut self, names: Vec<(String, String)>) -> PyResult<RenamedTips> {
        self.rename(TreeRenameParameters::Map(names), &[])
    }

    /// Replace names using a CSV or TSV file with a header row
    /// and two columns: old name and new name.
    fn replace_id_from_file(&mut self, path: &str) -> PyResult<RenamedTips> {
        let path = PathBuf::from(path);
        let names = delimited::try_parse_delimited_text(&path).map_err(to_py_err)?;
        let auxiliary = [(String::from("rename_map"), path)];
        self.rename(TreeRenameParameters::Map(names), &auxiliary)
    }

    /// Remove a string from the names.
    fn remove_string(&mut self, input_str: String) -> PyResult<RenamedTips> {
        self.rename_by(TipRename::Remove(input_str))
    }

    /// Remove the first regex match from the names, or all matches if `all` is true.
    #[pyo3(signature = (regex, all=false))]
    fn remove_regex(&mut self, regex: String, all: bool) -> PyResult<RenamedTips> {
        self.rename_by(TipRename::RemoveRegex(regex, all))
    }

    /// Replace a string in the names.
    fn replace_string(&mut self, from: String, to: String) -> PyResult<RenamedTips> {
        self.rename_by(TipRename::Replace(from, to))
    }

    /// Replace the first regex match in the names, or all matches if `all` is true.
    #[pyo3(signature = (regex, to, all=false))]
    fn replace_regex(&mut self, regex: String, to: String, all: bool) -> PyResult<RenamedTips> {
        self.rename_by(TipRename::ReplaceRegex(regex, to, all))
    }
}

impl TreeRenaming {
    fn rename_by(&mut self, rule: TipRename) -> PyResult<RenamedTips> {
        self.rename(TreeRenameParameters::Rule(rule), &[])
    }

    fn rename(
        &mut self,
        params: TreeRenameParameters,
        auxiliary: &[(String, PathBuf)],
    ) -> PyResult<RenamedTips> {
        let parse_opts = ParseOptions {
            parse_annotations: self.write_opts.write_annotations,
            ..Default::default()
        };
        let handle = Renaming::new(
            &self.input_fmt,
            &self.output_fmt,
            &self.output_path,
            &params,
        )
        .with_parse_options(parse_opts)
        .with_write_options(self.write_opts.clone())
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()));
        if self.dry_run {
            return handle
                .dry_run(&self.input_files)
                .map(Some)
                .map_err(to_py_err);
        }
        let written = handle
            .rename_with_report(&self.input_files, false, auxiliary)
            .map_err(to_py_err)?;
        self.last_report = Some(written.path);
        Ok(None)
    }
}
