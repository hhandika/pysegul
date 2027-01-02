use std::path::PathBuf;

use pyo3::{prelude::*, types::PyDict};
use segul_core::{
    core::contig::summarize::ContigSummaryHandler,
    helper::{finder::ContigFileFinder, types::ContigFmt},
    plot::contig::plot_contig_summary,
};

use crate::common::{
    ChecksumOptions, append_plots_to_report, output_dict, parse, parse_checksum, path_str,
    report_context, to_paths, to_py_err,
};
use crate::plot::{PlotOptions, write_plots};

const INPUT_FMT_ERR: &str = "Invalid input format. Valid options: 'auto', 'fasta', 'gzip'";

/// Summarize contig assemblies.
///
/// input_fmt: 'auto', 'fasta', or 'gzip'.
/// output_dir: Output directory.
/// output_prefix: Name of the output files.
/// plot: Chart options. Writes charts when set.
/// min_length: Leave out contigs shorter than this length in bp.
///
/// The run methods return a dict of output paths: 'summary', 'report',
/// and 'plots' (a list).
#[pyclass]
pub(crate) struct ContigSummary {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: ContigFmt,
    output_dir: PathBuf,
    output_prefix: Option<String>,
    plot: Option<PlotOptions>,
    checksum: ChecksumOptions,
    min_length: usize,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl ContigSummary {
    #[new]
    #[pyo3(signature = (input_fmt, output_dir, output_prefix=None, plot=None, checksum=None, min_length=0, checksum_algorithm=None))]
    fn new(
        input_fmt: &str,
        output_dir: &str,
        output_prefix: Option<String>,
        plot: Option<PlotOptions>,
        checksum: Option<&str>,
        min_length: usize,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, INPUT_FMT_ERR)?,
            output_dir: PathBuf::from(output_dir),
            output_prefix,
            plot,
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            min_length,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Summarize the given contig files.
    fn from_files<'py>(
        &mut self,
        py: Python<'py>,
        input_files: Vec<String>,
    ) -> PyResult<Bound<'py, PyDict>> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.summarize_contigs(py)
    }

    /// Summarize the contig files in a directory.
    fn from_dir<'py>(&mut self, py: Python<'py>, input_dir: &str) -> PyResult<Bound<'py, PyDict>> {
        let dir = PathBuf::from(input_dir);
        self.input_files = ContigFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
        self.summarize_contigs(py)
    }
}

impl ContigSummary {
    fn summarize_contigs<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let prefix = self.output_prefix.as_deref();
        let files =
            ContigSummaryHandler::new(&self.input_files, &self.input_fmt, &self.output_dir, prefix)
                .with_min_length(self.min_length)
                .with_report_context(report_context(self.checksum, self.input_dir.as_deref()))
                .try_summarize()
                .map_err(to_py_err)?;
        let plots = write_plots(self.plot.as_ref(), &self.output_dir, prefix, |writer| {
            plot_contig_summary(&files.summary, writer)
        })?;
        append_plots_to_report(&files.report, &self.output_dir, &plots)?;
        self.last_report = Some(files.report.clone());
        let outputs = output_dict(
            py,
            &[
                ("summary", Some(&files.summary)),
                ("report", Some(&files.report)),
            ],
        )?;
        outputs.set_item("plots", plots)?;
        Ok(outputs)
    }
}
