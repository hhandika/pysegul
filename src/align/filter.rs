use std::path::PathBuf;

use pyo3::{exceptions::PyValueError, prelude::*};
use segul_core::{
    core::align::filter::{AlignmentFiltering as SeqFilter, FilteringParameters},
    helper::{
        finder::{IDs, SeqFileFinder},
        types::{DataType, InputFmt, OutputFmt, PartitionFmt},
    },
    report::{
        report_path,
        spec::{AlignFilterCriterion, AlignFilterParams, canonical},
    },
};

use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, SEQ_OUTPUT_FMT_ERR, parse,
    parse_checksum, path_str, report_context, to_paths, to_py_err,
};

use super::PARTITION_FMT_ERR;

/// Filter alignments. Set the input with `input_files` or `input_dir`,
/// then call a filtering method.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// output_fmt: 'fasta', 'nexus', 'phylip', or their interleaved forms.
/// is_concat: Concatenate the alignments that pass the filter.
/// prefix: Name of the concatenated alignment. Required with `is_concat`.
/// partition_fmt: Partition format of the concatenated alignment.
///     Required with `is_concat`.
#[pyclass]
pub(crate) struct AlignmentFiltering {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_path: PathBuf,
    output_fmt: OutputFmt,
    // Prefix and partition format of the concatenated alignment.
    concat: Option<(PathBuf, PartitionFmt)>,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl AlignmentFiltering {
    #[new]
    #[pyo3(signature = (input_fmt, datatype, output_path, output_fmt, is_concat=false, prefix=None, partition_fmt=None, checksum=None, checksum_algorithm=None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_path: &str,
        output_fmt: &str,
        is_concat: bool,
        prefix: Option<String>,
        partition_fmt: Option<String>,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        let concat = if is_concat {
            match (prefix, partition_fmt) {
                (Some(prefix), Some(part_fmt)) => {
                    Some((PathBuf::from(prefix), parse(&part_fmt, PARTITION_FMT_ERR)?))
                }
                _ => {
                    return Err(PyValueError::new_err(
                        "Concatenation requires `prefix` and `partition_fmt`.",
                    ));
                }
            }
        } else {
            None
        };
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, SEQ_INPUT_FMT_ERR)?,
            datatype: parse(datatype, SEQ_DATA_TYPE_ERR)?,
            output_path: PathBuf::from(output_path),
            output_fmt: parse(output_fmt, SEQ_OUTPUT_FMT_ERR)?,
            concat,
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

    /// Keep alignments with at least `percent_taxa` (0.0 - 1.0) of all taxa.
    fn minimal_taxa(&mut self, percent_taxa: f64) -> PyResult<()> {
        let taxon_count = IDs::new(&self.input_files, &self.input_fmt, &self.datatype)
            .id_unique()
            .len();
        let min_taxa = (percent_taxa * taxon_count as f64).floor() as usize;
        self.filter(
            FilteringParameters::MinTax(min_taxa),
            AlignFilterCriterion::MinTaxPercent {
                percent: percent_taxa,
                resolved_min_taxa: Some(min_taxa),
            },
        )
    }

    /// Keep alignments with at least `min_taxa` taxa.
    fn minimal_taxa_count(&mut self, min_taxa: usize) -> PyResult<()> {
        self.filter(
            FilteringParameters::MinTax(min_taxa),
            AlignFilterCriterion::MinTaxCount { min_taxa },
        )
    }

    /// Keep alignments at least `min_length` sites long.
    fn minimal_length(&mut self, min_length: usize) -> PyResult<()> {
        self.filter(
            FilteringParameters::MinLen(min_length),
            AlignFilterCriterion::MinLen {
                min_len: min_length,
            },
        )
    }

    /// Keep alignments at most `max_length` sites long.
    fn maximal_length(&mut self, max_length: usize) -> PyResult<()> {
        self.filter(
            FilteringParameters::MaxLen(max_length),
            AlignFilterCriterion::MaxLen {
                max_len: max_length,
            },
        )
    }

    /// Keep alignments with at least `min_parsimony` parsimony informative sites.
    fn minimal_parsimony_inf(&mut self, min_parsimony: usize) -> PyResult<()> {
        self.filter(
            FilteringParameters::MinParsInf(min_parsimony),
            AlignFilterCriterion::MinParsInf {
                min_pars_inf: min_parsimony,
            },
        )
    }

    /// Keep alignments with at most `max_parsimony` parsimony informative sites.
    fn maximal_parsimony_inf(&mut self, max_parsimony: usize) -> PyResult<()> {
        self.filter(
            FilteringParameters::MaxParsInf(max_parsimony),
            AlignFilterCriterion::MaxParsInf {
                max_pars_inf: max_parsimony,
            },
        )
    }

    /// Keep alignments whose share of parsimony informative sites
    /// is at least `percent_informative` (0.0 - 1.0).
    fn percent_informative(&mut self, percent_informative: f64) -> PyResult<()> {
        self.filter(
            FilteringParameters::PercInf(percent_informative),
            AlignFilterCriterion::PercentInf {
                percent_inf: percent_informative,
                resolved_min_pinf: None,
            },
        )
    }

    /// Keep alignments whose proportion of missing data (gaps and '?')
    /// is at most `max_missing` (0.0 - 1.0).
    fn missing_data(&mut self, max_missing: f64) -> PyResult<()> {
        self.filter(
            FilteringParameters::MissingData(max_missing),
            AlignFilterCriterion::MissingData { max_missing },
        )
    }

    /// Keep alignments that contain all of the given taxa.
    fn contain_taxa(&mut self, taxon_id: Vec<String>) -> PyResult<()> {
        self.filter(
            FilteringParameters::TaxonAll(taxon_id.clone()),
            AlignFilterCriterion::TaxonAll { taxa: taxon_id },
        )
    }
}

impl AlignmentFiltering {
    fn filter(
        &mut self,
        parameter: FilteringParameters,
        criterion: AlignFilterCriterion,
    ) -> PyResult<()> {
        let mut handle = SeqFilter::new(
            &self.input_files,
            &self.input_fmt,
            &self.datatype,
            &self.output_path,
            &parameter,
        )
        .with_report_context(report_context(self.checksum, self.input_dir.as_deref()));
        let report_params = match &self.concat {
            Some((prefix, partition_fmt)) => {
                handle.set_concat(&self.output_fmt, partition_fmt, prefix);
                let prefix_name = prefix
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(str::to_string);
                AlignFilterParams {
                    input_format: canonical::input_fmt(&self.input_fmt).to_string(),
                    datatype: canonical::datatype(&self.datatype).to_string(),
                    criterion,
                    concat: true,
                    output_format: Some(canonical::output_fmt(&self.output_fmt).to_string()),
                    partition_format: Some(canonical::partition_fmt(partition_fmt).to_string()),
                    prefix: prefix_name,
                }
            }
            None => AlignFilterParams {
                input_format: canonical::input_fmt(&self.input_fmt).to_string(),
                datatype: canonical::datatype(&self.datatype).to_string(),
                criterion,
                concat: false,
                output_format: None,
                partition_format: None,
                prefix: None,
            },
        };
        let report_prefix = report_params.prefix.clone();
        handle
            .filter_with_report(report_params, &[])
            .map_err(to_py_err)?;
        self.last_report = Some(report_path(&self.output_path, report_prefix.as_deref()));
        Ok(())
    }
}
