//! Chart options shared by the summary classes.

use std::path::{Path, PathBuf};

use pyo3::{exceptions::PyValueError, prelude::*};
use segul_core::color::{Colormap, CvdKind, Palette};
use segul_core::plot::{
    batch::PlotWriter,
    fonts::PlotFonts,
    spec::{DEFAULT_DPI, PlotFormat, PlotStyle},
    typst::{TypstOptions, TypstPdfStandard},
};

use crate::common::{parse, path_str, to_py_err};

const PLOT_DIR: &str = "plots";
const FORMAT_ERR: &str = "Invalid plot format. Valid options: 'png', 'svg', 'pdf', 'typst'";
const DPI_ERR: &str = "Invalid dpi. Use 72 to 1200";
const PALETTE_ERR: &str = "Invalid palette. Valid options: 'dark2', 'okabe-ito', \
    'tol-bright', 'tol-muted', 'set2', 'paired', 'set1'";
const COLORMAP_ERR: &str = "Invalid colormap. Valid options: 'viridis', 'cividis', \
    'magma', 'inferno', 'plasma', 'blues', 'greens', 'ylgnbu', 'ylorrd', \
    'rdbu', 'puor', 'brbg'";
const CVD_ERR: &str = "Invalid color vision deficiency. Valid options: \
    'protanopia', 'deuteranopia', 'tritanopia', 'achromatopsia'";

/// Chart options for summary classes. Charts are written to `<output>/plots`.
///
/// format: 'png', 'svg', 'pdf', or 'typst'.
/// font: Font file for text. Defaults to the system fonts.
/// palette: Colors for series, e.g. 'dark2' or 'okabe-ito'.
/// colormap: Colors for heatmaps, e.g. 'viridis'.
/// cvd: Simulate a color vision deficiency, e.g. 'deuteranopia'.
/// dpi: Resolution of PNG charts, 72 to 1200.
/// archival: Write PDF charts for long-term storage (PDF/A-2b).
#[pyclass(frozen, from_py_object)]
#[derive(Clone)]
pub(crate) struct PlotOptions {
    format: PlotFormat,
    font: Option<PathBuf>,
    style: PlotStyle,
    archival: bool,
}

#[pymethods]
impl PlotOptions {
    #[new]
    #[pyo3(signature = (
        format="png",
        font=None,
        palette="dark2",
        colormap="viridis",
        cvd=None,
        dpi=DEFAULT_DPI,
        archival=false,
    ))]
    fn new(
        format: &str,
        font: Option<String>,
        palette: &str,
        colormap: &str,
        cvd: Option<&str>,
        dpi: u32,
        archival: bool,
    ) -> PyResult<Self> {
        if !(72..=1200).contains(&dpi) {
            return Err(PyValueError::new_err(DPI_ERR));
        }
        let cvd: Option<CvdKind> = cvd.map(|c| parse(c, CVD_ERR)).transpose()?;
        Ok(Self {
            format: parse(format, FORMAT_ERR)?,
            font: font.map(PathBuf::from),
            style: PlotStyle {
                palette: parse::<Palette>(palette, PALETTE_ERR)?,
                colormap: parse::<Colormap>(colormap, COLORMAP_ERR)?,
                cvd,
                ..Default::default()
            }
            .with_dpi(dpi),
            archival,
        })
    }
}

impl PlotOptions {
    /// Write the charts produced by `plot` into `<output>/plots`.
    /// Returns the chart paths.
    pub(crate) fn write<F>(
        &self,
        output: &Path,
        prefix: Option<&str>,
        plot: F,
    ) -> PyResult<Vec<String>>
    where
        F: FnOnce(&PlotWriter) -> Vec<PathBuf>,
    {
        let fonts = self.fonts()?;
        let plot_dir = output.join(PLOT_DIR);
        let writer = PlotWriter::new(&plot_dir, prefix, &self.format, &self.style, &fonts)
            .with_typst_options(self.typst_options());
        Ok(plot(&writer).iter().map(|p| path_str(p)).collect())
    }

    fn typst_options(&self) -> TypstOptions {
        TypstOptions {
            pdf_standard: if self.archival {
                TypstPdfStandard::PdfA2b
            } else {
                TypstPdfStandard::Default
            },
            ..Default::default()
        }
    }

    fn fonts(&self) -> PyResult<PlotFonts> {
        let fonts = match &self.font {
            Some(path) => {
                let mut fonts = PlotFonts::new();
                fonts.add_font_file(path).map_err(to_py_err)?;
                fonts
            }
            None => PlotFonts::system(),
        };
        if fonts.is_empty() && self.format.needs_fonts() {
            return Err(PyValueError::new_err(
                "No fonts found for charts. Set `font` or use format='typst'.",
            ));
        }
        Ok(fonts)
    }
}

/// Write charts when `plot` is set. Returns the chart paths.
pub(crate) fn write_plots<F>(
    plot: Option<&PlotOptions>,
    output: &Path,
    prefix: Option<&str>,
    f: F,
) -> PyResult<Vec<String>>
where
    F: FnOnce(&PlotWriter) -> Vec<PathBuf>,
{
    match plot {
        Some(options) => options.write(output, prefix, f),
        None => Ok(Vec::new()),
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PlotOptions>()?;
    Ok(())
}
