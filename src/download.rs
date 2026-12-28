//! Download data from GenBank and ENA by accession.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use pyo3::{exceptions::PyValueError, prelude::*, types::PyDict};
use segul_core::core::download::{
    AccessionDownload, ConcurrencyProfile, ConsoleProgress, DatabaseSource, DownloadConfig,
    DownloadContent, DownloadOptions, DownloadOutcome, SequenceGrouping, SequenceNaming,
    parse_accessions,
};

use crate::common::{path_str, to_py_err};

/// The variable that Entrez Direct and NCBI Datasets read.
const API_KEY_VAR: &str = "NCBI_API_KEY";

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<AssemblyDownload>()?;
    m.add_class::<ReadDownload>()?;
    m.add_class::<SequenceDownload>()?;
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

    /// Download on another thread, so Ctrl+C can stop it from this one.
    fn run<'py>(&self, py: Python<'py>, accessions: Vec<String>) -> PyResult<Bound<'py, PyDict>> {
        let cancelled = Arc::new(AtomicBool::new(false));
        let mut interrupt = None;
        let result = thread::scope(|scope| {
            let download = scope.spawn(|| self.download(&accessions, Arc::clone(&cancelled)));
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

    fn download(
        &self,
        accessions: &[String],
        cancelled: Arc<AtomicBool>,
    ) -> Result<DownloadOutcome, String> {
        let progress = Arc::new(ConsoleProgress::new(cancelled));
        let result = AccessionDownload::new(
            accessions,
            self.source,
            self.content,
            &self.output_path,
            self.config.clone(),
        )
        .with_options(self.options.clone())
        .with_trimming(self.trims_to_frame)
        .run(progress.clone());
        progress.finish();
        result.map_err(|err| format!("{err:#}"))
    }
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
