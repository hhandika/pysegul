use std::path::PathBuf;

use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use segul_core::{
    core::align::summarize::AlignmentSummary as SeqStats,
    helper::{
        finder::SeqFileFinder,
        types::{DataType, InputFmt},
    },
    plot::align::plot_alignment_summary,
};

use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, append_plots_to_report, output_dict,
    parse, parse_checksum, path_str, report_context, to_paths, to_py_err,
};
use crate::plot::{PlotOptions, write_plots};

const INTERVAL_ERR: &str = "Invalid summary interval. Valid options: 1, 2, 5, 10";

/// Summarize alignments.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// summary_interval: Step of the missing data summary, in percent. 1, 2, 5, or 10.
/// output_prefix: Name of the output files.
/// per_locus: Also write one taxon table per locus in the per_locus directory.
/// plot: Write charts of the combined summary.
/// checksum: Record file checksums for 'inputs', 'outputs', 'all', or 'none'.
/// checksum_algorithm: 'sha256' or 'blake3'.
///
/// Both run methods return 'locus', 'taxon', 'text', and 'report' paths,
/// 'per_locus_dir' (None unless requested), and a list of 'plots'.
#[pyclass]
pub(crate) struct AlignmentSummary {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_path: PathBuf,
    summary_interval: usize,
    output_prefix: Option<String>,
    per_locus: bool,
    plot: Option<PlotOptions>,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl AlignmentSummary {
    #[new]
    #[pyo3(signature = (
        input_fmt,
        datatype,
        output_path,
        summary_interval=5,
        output_prefix=None,
        per_locus=false,
        plot=None,
        checksum=None,
        checksum_algorithm=None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_path: &str,
        summary_interval: usize,
        output_prefix: Option<String>,
        per_locus: bool,
        plot: Option<PlotOptions>,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        if ![1, 2, 5, 10].contains(&summary_interval) {
            return Err(PyValueError::new_err(format!(
                "{} Got '{}'.",
                INTERVAL_ERR, summary_interval
            )));
        }
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, SEQ_INPUT_FMT_ERR)?,
            datatype: parse(datatype, SEQ_DATA_TYPE_ERR)?,
            output_path: PathBuf::from(output_path),
            summary_interval,
            output_prefix,
            per_locus,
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

    /// Summarize the given alignment files.
    fn from_files<'py>(
        &mut self,
        py: Python<'py>,
        input_files: Vec<String>,
    ) -> PyResult<Bound<'py, PyDict>> {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
        self.summarize_alignments(py)
    }

    /// Summarize the alignment files in a directory.
    fn from_dir<'py>(&mut self, py: Python<'py>, input_dir: &str) -> PyResult<Bound<'py, PyDict>> {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
        self.summarize_alignments(py)
    }
}

impl AlignmentSummary {
    fn summarize_alignments<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let mut handle = SeqStats::new(
            &self.input_fmt,
            &self.output_path,
            self.summary_interval,
            &self.datatype,
        )
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()));
        let prefix = self.output_prefix.as_deref();
        let files = if self.per_locus {
            handle.summarize_per_locus(&self.input_files, prefix)
        } else {
            handle.try_summarize_all(&self.input_files, prefix)
        }
        .map_err(to_py_err)?;
        let plots = write_plots(self.plot.as_ref(), &self.output_path, prefix, |writer| {
            plot_alignment_summary(&files, writer)
        })?;
        append_plots_to_report(&files.report, &self.output_path, &plots)?;
        self.last_report = Some(files.report.clone());
        let outputs = output_dict(
            py,
            &[
                ("locus", Some(&files.locus)),
                ("taxon", Some(&files.taxon)),
                ("text", Some(&files.text)),
                ("report", Some(&files.report)),
                ("per_locus_dir", files.per_locus_dir.as_deref()),
            ],
        )?;
        outputs.set_item("plots", plots)?;
        Ok(outputs)
    }
}
