use std::path::PathBuf;

use pyo3::{exceptions::PyValueError, prelude::*};
use segul_core::{
    core::align::partition::PartitionConverter,
    helper::{
        partition::construct_partition_path,
        types::{DataType, PartitionFmt},
    },
    report::report_path,
};

use crate::common::{
    ChecksumOptions, SEQ_DATA_TYPE_ERR, parse, parse_checksum, path_str, report_context,
};

use super::PARTITION_FMT_ERR;

/// Convert partition files to another format.
///
/// input_fmt: Input partition format. 'charset', 'nexus', or 'raxml'.
/// datatype: 'dna', 'aa', or 'ignore'.
/// output_dir: Output directory.
/// output_fmt: Output partition format. Add '-codon' for codon partitions.
/// check_partition: Check that the partitions are valid.
#[pyclass]
pub(crate) struct PartitionConversion {
    input_fmt: PartitionFmt,
    datatype: DataType,
    output_dir: PathBuf,
    output_format: PartitionFmt,
    check_partition: bool,
    checksum: ChecksumOptions,
    last_report: Option<PathBuf>,
}

#[pymethods]
impl PartitionConversion {
    #[new]
    #[pyo3(signature = (input_fmt, datatype, output_dir, output_fmt, check_partition=true, checksum=None, checksum_algorithm=None))]
    fn new(
        input_fmt: &str,
        datatype: &str,
        output_dir: &str,
        output_fmt: &str,
        check_partition: bool,
        checksum: Option<&str>,
        checksum_algorithm: Option<&str>,
    ) -> PyResult<Self> {
        Ok(Self {
            input_fmt: parse(input_fmt, PARTITION_FMT_ERR)?,
            datatype: parse(datatype, SEQ_DATA_TYPE_ERR)?,
            output_dir: PathBuf::from(output_dir),
            output_format: parse(output_fmt, PARTITION_FMT_ERR)?,
            check_partition,
            checksum: parse_checksum(checksum, checksum_algorithm)?,
            last_report: None,
        })
    }

    /// Path to the last written `report.json`, if run.
    #[getter]
    fn report_path(&self) -> Option<String> {
        self.last_report.as_deref().map(path_str)
    }

    /// Convert the given partition files.
    fn from_files(&mut self, input_files: Vec<String>) -> PyResult<()> {
        let ctx = report_context(self.checksum, None);
        for input in input_files.iter().map(PathBuf::from) {
            let file_name = input.file_name().ok_or_else(|| {
                PyValueError::new_err(format!("Invalid file name: {}", input.display()))
            })?;
            let output_path =
                construct_partition_path(&self.output_dir.join(file_name), &self.output_format);
            PartitionConverter::new(&input, &self.input_fmt, &output_path, &self.output_format)
                .with_report_context(ctx.clone())
                .try_convert_with_report(&self.datatype, !self.check_partition)
                .map_err(|e| PyValueError::new_err(e.to_string()))?;
            self.last_report = Some(report_path(&self.output_dir, None));
        }
        Ok(())
    }
}
