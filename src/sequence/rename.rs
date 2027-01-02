//! Rename sequence IDs on many alignments at once.

use std::path::PathBuf;

use pyo3::prelude::*;
use segul_core::{
    core::sequence::rename::{
        SeqRenamingParameters, SequenceRenaming as Renaming, SequenceRenamingDry,
    },
    helper::{
        finder::SeqFileFinder,
        types::{DataType, InputFmt, OutputFmt},
    },
    parser::delimited,
    report::{
        report_path,
        spec::{SequenceRenameParams, canonical},
    },
};

use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, SEQ_INPUT_FMT_ERR, SEQ_OUTPUT_FMT_ERR, parse,
    parse_checksum, path_str, report_context, to_paths, to_py_err,
};

macro_rules! rename_seq {
    ($self: ident, $params: ident, $mode: expr, $from: expr, $to: expr, $all: expr, $auxiliary: expr) => {
        let report_params = SequenceRenameParams {
            input_format: canonical::input_fmt(&$self.input_fmt).to_string(),
            datatype: canonical::datatype(&$self.datatype).to_string(),
            output_format: canonical::output_fmt(&$self.output_format).to_string(),
            dry_run: $self.dry_run,
            mode: String::from($mode),
            from: $from,
            to: $to,
            all_matches: $all,
        };
        if $self.dry_run {
            SequenceRenamingDry::new(&$self.input_fmt, &$self.datatype, &$params)
                .dry_run(&$self.input_files);
        } else {
            Renaming::new(
                &$self.input_fmt,
                &$self.datatype,
                &$self.output_path,
                &$self.output_format,
                &$params,
            )
            .with_report_context(report_context($self.checksum, $self.input_dir.as_deref()))
            .rename_with_report(&$self.input_files, report_params, $auxiliary)
            .map_err(to_py_err)?;
            $self.last_report = Some(report_path(&$self.output_path, None));
        }
    };
}

/// Rename sequence IDs. Set the input with `input_files` or `input_dir`,
/// then call a renaming method.
///
/// input_fmt: 'auto', 'fasta', 'nexus', or 'phylip'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_path: Output directory.
/// output_format: 'fasta', 'nexus', 'phylip', or their interleaved forms.
/// dry_run: Log the renaming results without writing any files.
#[pyclass]
pub(crate) struct SequenceRenaming {
    input_files: Vec<PathBuf>,
    input_dir: Option<PathBuf>,
    input_fmt: InputFmt,
    datatype: DataType,
    output_path: PathBuf,
    output_format: OutputFmt,
    dry_run: bool,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl SequenceRenaming {
    #[new]
    #[pyo3(signature = (input_fmt, datatype, output_path, output_format, dry_run=false, checksum=None, checksum_algorithm=None))]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_path: &str,
        output_format: &str,
        dry_run: bool,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        Ok(Self {
            input_files: Vec::new(),
            input_dir: None,
            input_fmt: parse(input_fmt, SEQ_INPUT_FMT_ERR)?,
            datatype: parse(datatype, SEQ_DATA_TYPE_ERR)?,
            output_path: PathBuf::from(output_path),
            output_format: parse(output_format, SEQ_OUTPUT_FMT_ERR)?,
            dry_run,
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Input sequence files.
    #[setter(input_files)]
    fn set_input_files(&mut self, input_files: Vec<String>) {
        self.input_dir = None;
        self.input_files = to_paths(input_files);
    }

    /// Directory of input sequence files.
    #[setter(input_dir)]
    fn set_input_dir(&mut self, input_dir: &str) {
        let dir = PathBuf::from(input_dir);
        self.input_files = SeqFileFinder::new(&dir).find(&self.input_fmt);
        self.input_dir = Some(dir);
    }

    /// Replace IDs using a list of (original ID, new ID) pairs.
    fn replace_id(&mut self, names: Vec<(String, String)>) -> PyResult<()> {
        let params = SeqRenamingParameters::RnId(names);
        rename_seq!(self, params, "replace_id", None, None, false, &[]);
        Ok(())
    }

    /// Replace IDs using a CSV or TSV file with a header row
    /// and two columns: original ID and new ID.
    fn replace_id_from_file(&mut self, path: &str) -> PyResult<()> {
        let path_buf = PathBuf::from(path);
        let names = delimited::parse_delimited_text(&path_buf);
        let params = SeqRenamingParameters::RnId(names);
        let auxiliary = [(String::from("id_map"), path_buf)];
        rename_seq!(self, params, "replace_id", None, None, false, &auxiliary);
        Ok(())
    }

    /// Remove a string from the IDs.
    fn remove_string(&mut self, input_str: &str) -> PyResult<()> {
        let params = SeqRenamingParameters::RmStr(input_str.to_string());
        rename_seq!(
            self,
            params,
            "remove_str",
            Some(input_str.to_string()),
            None,
            false,
            &[]
        );
        Ok(())
    }

    /// Remove the first regex match from the IDs, or all matches if `all` is true.
    #[pyo3(signature = (regex, all=false))]
    fn remove_regex(&mut self, regex: &str, all: bool) -> PyResult<()> {
        let params = SeqRenamingParameters::RmRegex(regex.to_string(), all);
        rename_seq!(
            self,
            params,
            "remove_regex",
            Some(regex.to_string()),
            None,
            all,
            &[]
        );
        Ok(())
    }

    /// Replace a string in the IDs.
    fn replace_string(&mut self, from: &str, to: &str) -> PyResult<()> {
        let params = SeqRenamingParameters::RpStr(from.to_string(), to.to_string());
        rename_seq!(
            self,
            params,
            "replace_str",
            Some(from.to_string()),
            Some(to.to_string()),
            false,
            &[]
        );
        Ok(())
    }

    /// Replace the first regex match in the IDs, or all matches if `all` is true.
    #[pyo3(signature = (regex, to, all=false))]
    fn replace_regex(&mut self, regex: &str, to: &str, all: bool) -> PyResult<()> {
        let params = SeqRenamingParameters::RpRegex(regex.to_string(), to.to_string(), all);
        rename_seq!(
            self,
            params,
            "replace_regex",
            Some(regex.to_string()),
            Some(to.to_string()),
            all,
            &[]
        );
        Ok(())
    }
}
