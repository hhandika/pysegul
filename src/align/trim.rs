//! Trim alignment sites across many alignments at once.

use std::path::PathBuf;

use pyo3::prelude::*;
use segul_core::{
    core::align::trim::{AlignmentTrimming as Trimming, TrimOptions, TrimmingParameters},
    helper::{
        finder::SeqFileFinder,
        types::{DataType, InputFmt, OutputFmt},
    },
    report::{report_path, spec::AlignTrimCriterion},
};

use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, SEQ_OUTPUT_FMT_ERR, parse,
    parse_checksum, path_str, report_context, to_paths, to_py_err,
};

/// Trim alignment sites. Set the input with `input_files` or `input_dir`,
/// then call a trimming method.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// output_fmt: 'fasta', 'nexus', 'phylip', or their interleaved forms.
#[pyclass]
pub(crate) struct AlignmentTrimming {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_path: PathBuf,
    output_fmt: OutputFmt,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl AlignmentTrimming {
    #[new]
    #[pyo3(signature = (input_fmt, datatype, output_path, output_fmt, checksum=None, checksum_algorithm=None))]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_path: &str,
        output_fmt: &str,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, SEQ_INPUT_FMT_ERR)?,
            datatype: parse(datatype, SEQ_DATA_TYPE_ERR)?,
            output_path: PathBuf::from(output_path),
            output_fmt: parse(output_fmt, SEQ_OUTPUT_FMT_ERR)?,
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Input alignment files.
    #[setter(input_files)]
    fn set_input_files(&mut self, input_files: Vec<String>) {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
    }

    /// Directory of input alignment files.
    #[setter(input_dir)]
    fn set_input_dir(&mut self, input_dir: &str) {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
    }

    /// Remove sites whose proportion of missing data (gaps and '?')
    /// is above `max_missing` (0.0 - 1.0).
    fn missing_data(&mut self, max_missing: f64) -> PyResult<()> {
        self.run((&TrimmingParameters::MissingData(max_missing)).into(), None)
    }

    /// Trim based on a threshold of parsimony informative sites.
    fn parsimony_inf(&mut self, threshold: usize) -> PyResult<()> {
        self.run((&TrimmingParameters::ParsInf(threshold)).into(), None)
    }

    /// Trim by one or more criteria. Sites are kept when they meet all of them.
    ///
    /// max_missing: Largest proportion of missing data (0.0 - 1.0).
    /// auto_gap: Find a gap cutoff for each alignment.
    /// min_pars_inf: Fewest shared states of parsimony informative sites.
    /// remove_singletons: Keep only parsimony informative and constant sites.
    /// max_entropy: Largest Shannon entropy, scaled from 0.0 to 1.0.
    /// entropy_window: Sites on each side to average entropy over.
    /// codon: Remove whole codons.
    /// ends_only: Trim only the ends of alignments.
    /// min_block: Remove kept blocks shorter than this many sites.
    /// save_removed: Also write the removed sites.
    /// partition: Partition file to update, for a single alignment.
    #[pyo3(signature = (
        *, max_missing=None, auto_gap=false, min_pars_inf=None, remove_singletons=false,
        max_entropy=None, entropy_window=0, codon=false, ends_only=false, min_block=None,
        save_removed=false, partition=None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn trim(
        &mut self,
        max_missing: Option<f64>,
        auto_gap: bool,
        min_pars_inf: Option<usize>,
        remove_singletons: bool,
        max_entropy: Option<f64>,
        entropy_window: usize,
        codon: bool,
        ends_only: bool,
        min_block: Option<usize>,
        save_removed: bool,
        partition: Option<PathBuf>,
    ) -> PyResult<()> {
        // The order decides the reason recorded for sites that fail several,
        // as in the command line.
        let criteria = [
            max_missing.map(|max_missing| AlignTrimCriterion::MissingData { max_missing }),
            auto_gap.then_some(AlignTrimCriterion::AutoGap),
            min_pars_inf.map(|min_pars_inf| AlignTrimCriterion::ParsInf { min_pars_inf }),
            remove_singletons.then_some(AlignTrimCriterion::Singletons),
            max_entropy.map(|max_entropy| AlignTrimCriterion::Entropy {
                max_entropy,
                window: entropy_window,
            }),
        ];
        let options = TrimOptions {
            criteria: criteria.into_iter().flatten().collect(),
            codon,
            ends_only,
            min_block,
            save_removed,
        };
        self.run(options, partition)
    }
}

impl AlignmentTrimming {
    fn run(&mut self, options: TrimOptions, partition: Option<PathBuf>) -> PyResult<()> {
        Trimming::new(
            &self.input_files,
            &self.input_fmt,
            &self.datatype,
            &self.output_path,
            &self.output_fmt,
            &TrimmingParameters::None,
        )
        .with_options(options)
        .with_partition(partition)
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()))
        .trim_with_report()
        .map_err(to_py_err)?;
        self.last_report = Some(report_path(&self.output_path, None));
        Ok(())
    }
}
