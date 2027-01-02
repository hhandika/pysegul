//! Download data from GenBank, ENA, Zenodo, and Figshare.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use segul_core::core::download::{
    AccessionDownload, ConcurrencyProfile, ConsoleProgress, DatabaseSource, Dataset,
    DatasetDownload, DatasetFinder, DatasetQuery, DownloadConfig, DownloadContent, DownloadOptions,
    DownloadOutcome, FileKind, SequenceGrouping, SequenceNaming, parse_accessions,
};

use crate::common::{ChecksumOptions, path_str, report_context, to_py_err};

/// The variable that Entrez Direct and NCBI Datasets read.
const API_KEY_VAR: &str = "NCBI_API_KEY";

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<AssemblyDownload>()?;
    m.add_class::<FigshareDownload>()?;
    m.add_class::<ReadDownload>()?;
    m.add_class::<SequenceDownload>()?;
    m.add_class::<ZenodoDownload>()?;
    Ok(())
}

/// Download genome assemblies.
///
/// output_path: Output directory. Must be new or empty.
/// source: 'genbank' or 'ena'.
/// connections: Maximum connections per server. Defaults to the server's limit.
/// ncbi_api_key: Raises the GenBank request limit. Defaults to NCBI_API_KEY.
#[pyclass]
pub(crate) struct AssemblyDownload {
    task: Task,
}

#[pymethods]
impl AssemblyDownload {
    #[new]
    #[pyo3(signature = (output_path, source="genbank", connections=None, ncbi_api_key=None))]
    fn new(
        output_path: &str,
        source: &str,
        connections: Option<usize>,
        ncbi_api_key: Option<String>,
    ) -> PyResult<Self> {
        let content = DownloadContent::Assembly;
        let config = download_config(connections, ncbi_api_key)?;
        Ok(Self {
            task: Task::new(output_path, parse_source(source)?, content, config),
        })
    }

    /// Download the given accessions.
    fn from_accessions<'py>(
        &self,
        py: Python<'py>,
        accessions: Vec<String>,
    ) -> PyResult<Bound<'py, PyDict>> {
        self.task.run(py, accessions)
    }

    /// Download the accessions listed in a text file.
    fn from_file<'py>(&self, py: Python<'py>, path: &str) -> PyResult<Bound<'py, PyDict>> {
        self.task.run(py, read_accessions(path)?)
    }
}

/// Download FASTQ files from ENA.
///
/// output_path: Output directory. Must be new or empty.
/// connections: Maximum connections per server. Defaults to the server's limit.
#[pyclass]
pub(crate) struct ReadDownload {
    task: Task,
}

#[pymethods]
impl ReadDownload {
    #[new]
    #[pyo3(signature = (output_path, connections=None))]
    fn new(output_path: &str, connections: Option<usize>) -> PyResult<Self> {
        let config = download_config(connections, None)?;
        Ok(Self {
            task: Task::new(
                output_path,
                DatabaseSource::Ena,
                DownloadContent::Reads,
                config,
            ),
        })
    }

    /// Download the given runs, experiments, samples, or studies.
    fn from_accessions<'py>(
        &self,
        py: Python<'py>,
        accessions: Vec<String>,
    ) -> PyResult<Bound<'py, PyDict>> {
        self.task.run(py, accessions)
    }

    /// Download the accessions listed in a text file.
    fn from_file<'py>(&self, py: Python<'py>, path: &str) -> PyResult<Bound<'py, PyDict>> {
        self.task.run(py, read_accessions(path)?)
    }
}

/// Download sequences to FASTA.
///
/// output_path: Output directory. Must be new or empty.
/// content: 'nucleotide', 'coding', or 'protein'. ENA has no proteins.
/// source: 'genbank' or 'ena'.
/// gene: Keep only coding sequences of this gene.
/// trim: Start coding sequences at the first complete codon.
/// split: Write a file per record.
/// naming: 'species' or 'accession'.
/// connections: Maximum connections per server. Defaults to the server's limit.
/// ncbi_api_key: Raises the GenBank request limit. Defaults to NCBI_API_KEY.
#[pyclass]
pub(crate) struct SequenceDownload {
    task: Task,
}

#[pymethods]
impl SequenceDownload {
    #[new]
    #[pyo3(signature = (
        output_path,
        content="nucleotide",
        source="genbank",
        gene=None,
        trim=false,
        split=false,
        naming="species",
        connections=None,
        ncbi_api_key=None
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        output_path: &str,
        content: &str,
        source: &str,
        gene: Option<String>,
        trim: bool,
        split: bool,
        naming: &str,
        connections: Option<usize>,
        ncbi_api_key: Option<String>,
    ) -> PyResult<Self> {
        let content = match content {
            "nucleotide" => DownloadContent::Nucleotide,
            "coding" => DownloadContent::Coding,
            "protein" => DownloadContent::Protein,
            _ => {
                return Err(PyValueError::new_err(format!(
                    "Invalid sequence content. \
                    Valid options: 'nucleotide', 'coding', 'protein' Got '{content}'."
                )));
            }
        };
        if content != DownloadContent::Coding && (trim || gene.is_some()) {
            return Err(PyValueError::new_err(
                "`gene` and `trim` need content 'coding'.",
            ));
        }
        let naming = match naming {
            "species" => SequenceNaming::SpeciesAccession,
            "accession" => SequenceNaming::Accession,
            _ => {
                return Err(PyValueError::new_err(format!(
                    "Invalid sequence naming. Valid options: 'species', 'accession' Got '{naming}'."
                )));
            }
        };
        let config = download_config(connections, ncbi_api_key)?;
        let mut task = Task::new(output_path, parse_source(source)?, content, config);
        task.trims_to_frame = trim;
        task.options = DownloadOptions {
            grouping: Some(if split {
                SequenceGrouping::PerRecord
            } else {
                SequenceGrouping::SingleFile
            }),
            naming: Some(naming),
            gene: gene.unwrap_or_default(),
            file_name: String::new(),
        };
        Ok(Self { task })
    }

    /// Download the given accessions.
    fn from_accessions<'py>(
        &self,
        py: Python<'py>,
        accessions: Vec<String>,
    ) -> PyResult<Bound<'py, PyDict>> {
        self.task.run(py, accessions)
    }

    /// Download the accessions listed in a text file.
    fn from_file<'py>(&self, py: Python<'py>, path: &str) -> PyResult<Bound<'py, PyDict>> {
        self.task.run(py, read_accessions(path)?)
    }
}

/// Download the files of Zenodo records.
///
/// output_path: Output directory. Must be new or empty.
/// connections: Maximum connections per server. Defaults to the server's limit.
#[pyclass]
pub(crate) struct ZenodoDownload {
    task: RecordTask,
}

#[pymethods]
impl ZenodoDownload {
    #[new]
    #[pyo3(signature = (output_path, connections=None))]
    fn new(output_path: &str, connections: Option<usize>) -> PyResult<Self> {
        Ok(Self {
            task: RecordTask {
                output_path: PathBuf::from(output_path),
                source: DatabaseSource::Zenodo,
                config: download_config(connections, None)?,
            },
        })
    }

    /// Download a record by its number, DOI, or link.
    ///
    /// types: Keep only files of these types, such as 'tree' or 'archive'.
    /// files: Keep only files with these names.
    #[pyo3(signature = (record, types=None, files=None))]
    fn from_record<'py>(
        &self,
        py: Python<'py>,
        record: &str,
        types: Option<Vec<String>>,
        files: Option<Vec<String>>,
    ) -> PyResult<Bound<'py, PyDict>> {
        self.task.run(py, record, types, files)
    }

    /// List the files of a record and their size in bytes, without downloading.
    #[staticmethod]
    #[pyo3(signature = (record, types=None))]
    fn list_files<'py>(
        py: Python<'py>,
        record: &str,
        types: Option<Vec<String>>,
    ) -> PyResult<Bound<'py, PyDict>> {
        list_record_files(py, DatabaseSource::Zenodo, record, types)
    }
}

/// Download the files of Figshare records.
///
/// output_path: Output directory. Must be new or empty.
/// connections: Maximum connections per server. Defaults to the server's limit.
#[pyclass]
pub(crate) struct FigshareDownload {
    task: RecordTask,
}

#[pymethods]
impl FigshareDownload {
    #[new]
    #[pyo3(signature = (output_path, connections=None))]
    fn new(output_path: &str, connections: Option<usize>) -> PyResult<Self> {
        Ok(Self {
            task: RecordTask {
                output_path: PathBuf::from(output_path),
                source: DatabaseSource::Figshare,
                config: download_config(connections, None)?,
            },
        })
    }

    /// Download a record by its number, DOI, or link.
    ///
    /// types: Keep only files of these types, such as 'tree' or 'archive'.
    /// files: Keep only files with these names.
    #[pyo3(signature = (record, types=None, files=None))]
    fn from_record<'py>(
        &self,
        py: Python<'py>,
        record: &str,
        types: Option<Vec<String>>,
        files: Option<Vec<String>>,
    ) -> PyResult<Bound<'py, PyDict>> {
        self.task.run(py, record, types, files)
    }

    /// List the files of a record and their size in bytes, without downloading.
    #[staticmethod]
    #[pyo3(signature = (record, types=None))]
    fn list_files<'py>(
        py: Python<'py>,
        record: &str,
        types: Option<Vec<String>>,
    ) -> PyResult<Bound<'py, PyDict>> {
        list_record_files(py, DatabaseSource::Figshare, record, types)
    }
}

/// The download of one published record.
struct RecordTask {
    output_path: PathBuf,
    source: DatabaseSource,
    config: DownloadConfig,
}

impl RecordTask {
    fn run<'py>(
        &self,
        py: Python<'py>,
        record: &str,
        types: Option<Vec<String>>,
        files: Option<Vec<String>>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let mut dataset = find_record(py, &self.config, self.source, record, types)?;
        for name in files.iter().flatten() {
            if !dataset.files.iter().any(|file| file.name == *name) {
                return Err(PyValueError::new_err(format!("{record} has no {name}")));
            }
        }
        if let Some(names) = &files {
            dataset.retain_files(|file| names.contains(&file.name));
        }
        if dataset.files.is_empty() {
            return Err(PyValueError::new_err(format!(
                "{record} has no files that SEGUL reads"
            )));
        }
        run_download(py, |progress| {
            let ctx = report_context(ChecksumOptions::from_env(), None);
            DatasetDownload::new(
                std::slice::from_ref(&dataset),
                &self.output_path,
                self.config.clone(),
            )
            .with_report_context(ctx)
            .run(progress)
            .map_err(|err| format!("{err:#}"))
        })
    }
}

fn list_record_files<'py>(
    py: Python<'py>,
    source: DatabaseSource,
    record: &str,
    types: Option<Vec<String>>,
) -> PyResult<Bound<'py, PyDict>> {
    let dataset = find_record(py, &download_config(None, None)?, source, record, types)?;
    let files = PyDict::new(py);
    for file in &dataset.files {
        files.set_item(&file.name, file.bytes)?;
    }
    Ok(files)
}

/// Look up one record with the files that SEGUL reads.
fn find_record(
    py: Python<'_>,
    config: &DownloadConfig,
    source: DatabaseSource,
    record: &str,
    types: Option<Vec<String>>,
) -> PyResult<Dataset> {
    let kinds = types
        .unwrap_or_default()
        .iter()
        .map(|name| parse_kind(name))
        .collect::<PyResult<Vec<_>>>()?;
    let query = DatasetQuery::new(source, record).with_kinds(kinds);
    let page = py
        .detach(|| DatasetFinder::new(config).and_then(|finder| finder.find_blocking(&query)))
        .map_err(to_py_err)?;
    let mut datasets = page.datasets;
    match datasets.len() {
        0 => Err(PyValueError::new_err(format!("{record} was not found"))),
        1 => Ok(datasets.remove(0)),
        _ => Err(PyValueError::new_err(format!(
            "{record} has several records. Use a record number"
        ))),
    }
}

fn parse_kind(name: &str) -> PyResult<FileKind> {
    FileKind::from_name(name).ok_or_else(|| {
        let valid = FileKind::ALL.map(|kind| format!("'{}'", kind.name()));
        PyValueError::new_err(format!(
            "Invalid file type. Valid options: {} Got '{name}'.",
            valid.join(", ")
        ))
    })
}

struct Task {
    output_path: PathBuf,
    source: DatabaseSource,
    content: DownloadContent,
    options: DownloadOptions,
    config: DownloadConfig,
    trims_to_frame: bool,
}

impl Task {
    fn new(
        output_path: &str,
        source: DatabaseSource,
        content: DownloadContent,
        config: DownloadConfig,
    ) -> Self {
        Self {
            output_path: PathBuf::from(output_path),
            source,
            content,
            options: DownloadOptions::default(),
            config,
            trims_to_frame: false,
        }
    }

    fn run<'py>(&self, py: Python<'py>, accessions: Vec<String>) -> PyResult<Bound<'py, PyDict>> {
        run_download(py, |progress| {
            let ctx = report_context(ChecksumOptions::from_env(), None);
            AccessionDownload::new(
                &accessions,
                self.source,
                self.content,
                &self.output_path,
                self.config.clone(),
            )
            .with_options(self.options.clone())
            .with_trimming(self.trims_to_frame)
            .with_report_context(ctx)
            .run(progress)
            .map_err(|err| format!("{err:#}"))
        })
    }
}

/// Download on another thread, so Ctrl+C can stop it from this one.
fn run_download<'py>(
    py: Python<'py>,
    download: impl FnOnce(Arc<ConsoleProgress>) -> Result<DownloadOutcome, String> + Send,
) -> PyResult<Bound<'py, PyDict>> {
    let cancelled = Arc::new(AtomicBool::new(false));
    let progress = Arc::new(ConsoleProgress::new(Arc::clone(&cancelled)));
    let mut interrupt = None;
    let result = thread::scope(|scope| {
        let download = scope.spawn(move || {
            let result = download(Arc::clone(&progress));
            progress.finish();
            result
        });
        while !download.is_finished() {
            py.detach(|| thread::sleep(Duration::from_millis(20)));
            if interrupt.is_none()
                && let Err(err) = py.check_signals()
            {
                interrupt = Some(err);
                cancelled.store(true, Ordering::Relaxed);
            }
        }
        download.join()
    });
    if let Some(err) = interrupt {
        return Err(err);
    }
    let outcome = result
        .map_err(|_| PyValueError::new_err("The download failed unexpectedly."))?
        .map_err(to_py_err)?;
    outcome_dict(py, &outcome)
}

fn outcome_dict<'py>(py: Python<'py>, outcome: &DownloadOutcome) -> PyResult<Bound<'py, PyDict>> {
    let files: Vec<String> = outcome.files.iter().map(|file| path_str(file)).collect();
    let failures = PyDict::new(py);
    for failure in &outcome.failures {
        failures.set_item(&failure.accession, &failure.reason)?;
    }
    let dict = PyDict::new(py);
    dict.set_item("files", files)?;
    dict.set_item("completed", outcome.completed)?;
    dict.set_item("failures", failures)?;
    dict.set_item("report", outcome.report.as_deref().map(path_str))?;
    Ok(dict)
}

fn read_accessions(path: &str) -> PyResult<Vec<String>> {
    let text = fs::read_to_string(path)
        .map_err(|err| PyValueError::new_err(format!("Failed reading {path}: {err}")))?;
    Ok(parse_accessions(&text))
}

fn parse_source(source: &str) -> PyResult<DatabaseSource> {
    match source {
        "genbank" => Ok(DatabaseSource::GenBank),
        "ena" => Ok(DatabaseSource::Ena),
        _ => Err(PyValueError::new_err(format!(
            "Invalid source. Valid options: 'genbank', 'ena' Got '{source}'."
        ))),
    }
}

fn download_config(
    connections: Option<usize>,
    ncbi_api_key: Option<String>,
) -> PyResult<DownloadConfig> {
    if connections == Some(0) {
        return Err(PyValueError::new_err("`connections` must be at least 1."));
    }
    Ok(DownloadConfig {
        ncbi_api_key: ncbi_api_key.or_else(|| std::env::var(API_KEY_VAR).ok()),
        tool_name: "pysegul".to_string(),
        concurrency: connections.map_or(ConcurrencyProfile::Auto, ConcurrencyProfile::Max),
        ..Default::default()
    })
}
