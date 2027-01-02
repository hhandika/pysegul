//! Convert phylogenetic trees to another format.

use std::path::PathBuf;

use pyo3::prelude::*;
use segul_core::{
    core::tree::convert::TreeConversion as Converter,
    parser::tree::{ParseOptions, TreeFmt, TreeOutputFmt},
    writer::tree::TreeWriteOptions,
};

use super::{TREE_INPUT_FMT_ERR, TREE_OUTPUT_FMT_ERR, find_trees, write_options};
use crate::common::{
    ChecksumOptions, parse, parse_checksum, path_str, report_context, to_paths, to_py_err,
};

/// Convert trees to another format.
///
/// input_fmt: 'auto', 'newick', 'enewick', 'nexus', 'phyloxml', or 'nexml'.
/// output_path: Output directory.
/// output_fmt: 'newick', 'enewick', 'nexus', 'phyloxml', or 'nexml'.
/// translate: Write a TRANSLATE block in NEXUS trees.
/// strip_annotations: Leave out annotations and comments.
/// gzip: Compress the output trees.
#[pyclass]
pub(crate) struct TreeConversion {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: TreeFmt,
    output_path: PathBuf,
    output_fmt: TreeOutputFmt,
    write_opts: TreeWriteOptions,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl TreeConversion {
    #[new]
    #[pyo3(signature = (
        input_fmt,
        output_path,
        output_fmt="newick",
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

    /// Convert the given tree files.
    fn from_files(&mut self, input_files: Vec<String>) -> PyResult<()> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.convert()
    }

    /// Convert the tree files in a directory.
    fn from_dir(&mut self, input_dir: &str) -> PyResult<()> {
        let dir = PathBuf::from(input_dir);
        self.input_files = find_trees(&dir, &self.input_fmt)?;
        self.input_dir = Some(dir);
        self.convert()
    }
}

impl TreeConversion {
    fn convert(&mut self) -> PyResult<()> {
        let parse_opts = ParseOptions {
            parse_annotations: self.write_opts.write_annotations,
            ..Default::default()
        };
        let written = Converter::new(&self.input_fmt, &self.output_fmt)
            .with_parse_options(parse_opts)
            .with_write_options(self.write_opts.clone())
            .with_report_context(report_context(self.checksum, self.input_dir.as_deref()))
            .convert_with_report(&self.input_files, &self.output_path)
            .map_err(to_py_err)?;
        self.last_report = Some(written.path);
        Ok(())
    }
}
