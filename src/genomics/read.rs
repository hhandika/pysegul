use std::path::PathBuf;

use pyo3::{prelude::*, types::PyDict};
use segul_core::{
    core::read::summarize::GenomicReadSummary,
    helper::{
        finder::SeqReadFinder,
        types::{PhredOffset, SeqReadFmt, SummaryMode},
    },
    plot::read::plot_read_summary,
    stats::fastq::{DEFAULT_DUP_SKETCH_SIZE, qc::QcProfile},
};

use crate::common::{
    ChecksumOptions, append_plots_to_report, output_dict, parse, parse_checksum, path_str,
    report_context, to_paths, to_py_err,
};
use crate::plot::{PlotOptions, write_plots};

const INPUT_FMT_ERR: &str = "Invalid input format. Valid options: 'auto', 'fastq', 'gzip'";
const SUMMARY_MODE_ERR: &str =
    "Invalid summary mode. Valid options: 'minimal', 'basic', 'complete'";
const PHRED_ERR: &str = "Invalid phred offset. Valid options: 'auto', '33', '64'";
const QC_PROFILE_ERR: &str =
    "Invalid QC profile. Valid options: 'auto', 'short-wgs', 'amplicon', 'long-ont', 'long-hifi'";

/// Summarize FASTQ reads.
///
/// input_fmt: 'auto', 'fastq', or 'gzip'.
/// mode: 'minimal', 'basic', or 'complete' ('default' is accepted as an alias for 'basic').
///     Complete also writes per-position and relative-position statistics, distributions,
///     duplication, adapters, overrepresented sequences, paired-end/cohort summaries, and a JSON report.
/// output_path: Output directory.
/// output_prefix: Name of the output files.
/// phred: Quality score offset. 'auto', '33', or '64'.
/// dup_sketch_size: Distinct sequences kept to estimate duplication levels in complete mode, or 0 to count all.
/// plot: Chart options. Writes charts when set.
/// qc_profile: Quality-check profile: 'auto', 'short-wgs', 'amplicon', 'long-ont', or 'long-hifi'.
///
/// The run methods return a dict of output paths: 'summary', 'positions',
/// 'distributions', 'report', and 'plots' (a list).
#[pyclass]
pub(crate) struct ReadSummary {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: SeqReadFmt,
    mode: SummaryMode,
    output_path: PathBuf,
    output_prefix: Option<String>,
    phred: PhredOffset,
    dup_sketch_size: usize,
    qc_profile: QcProfile,
    plot: Option<PlotOptions>,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl ReadSummary {
    #[new]
    #[pyo3(signature = (
        input_fmt,
        mode,
        output_path,
        output_prefix=None,
        phred="auto",
        dup_sketch_size=DEFAULT_DUP_SKETCH_SIZE,
        plot=None,
        qc_profile="auto",
        checksum=None,
        checksum_algorithm=None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        input_fmt: &str,
        mode: &str,
        output_path: &str,
        output_prefix: Option<String>,
        phred: &str,
        dup_sketch_size: usize,
        plot: Option<PlotOptions>,
        qc_profile: &str,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, INPUT_FMT_ERR)?,
            mode: parse(mode, SUMMARY_MODE_ERR)?,
            output_path: PathBuf::from(output_path),
            output_prefix,
            phred: parse(phred, PHRED_ERR)?,
            dup_sketch_size,
            qc_profile: parse(qc_profile, QC_PROFILE_ERR)?,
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

    /// Summarize the given read files.
    fn from_files<'py>(
        &mut self,
        py: Python<'py>,
        input_files: Vec<String>,
    ) -> PyResult<Bound<'py, PyDict>> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.summarize_reads(py)
    }

    /// Summarize the read files in a directory.
    fn from_dir<'py>(&mut self, py: Python<'py>, input_dir: &str) -> PyResult<Bound<'py, PyDict>> {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqReadFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
        self.summarize_reads(py)
    }
}

impl ReadSummary {
    fn summarize_reads<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let prefix = self.output_prefix.as_deref();
        let files = GenomicReadSummary::new(
            &mut self.input_files,
            &self.input_fmt,
            &self.mode,
            &self.output_path,
            prefix,
        )
        .with_phred(self.phred)
        .with_dup_sketch_size(self.dup_sketch_size)
        .with_qc_profile(self.qc_profile)
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()))
        .try_summarize()
        .map_err(to_py_err)?;
        let plots = write_plots(self.plot.as_ref(), &self.output_path, prefix, |writer| {
            plot_read_summary(&files, writer)
        })?;
        if let Some(report) = files.report.as_deref() {
            append_plots_to_report(report, &self.output_path, &plots)?;
        }
        self.last_report = files.report.clone();
        let outputs = output_dict(
            py,
            &[
                ("summary", Some(&files.summary)),
                ("positions", files.positions.as_deref()),
                ("distributions", files.distributions.as_deref()),
                ("report", files.report.as_deref()),
            ],
        )?;
        outputs.set_item("plots", plots)?;
        Ok(outputs)
    }
}
