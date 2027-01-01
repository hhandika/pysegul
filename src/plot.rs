//! Chart options shared by the summary classes.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use pyo3::{exceptions::PyValueError, prelude::*};
use segul_core::color::{Colormap, CvdKind, Palette};
use segul_core::core::tree::{
    figure::{TreeAxisKind, TreeFigure, TreeFigureStyle, TreeScaleBarAlign, TreeScene},
    view::{TreeScale, TreeView},
};
use segul_core::parser::tree::{TreeFmt, parse_tree_file};
use segul_core::plot::{
    batch::PlotWriter,
    fonts::PlotFonts,
    spec::{ChartKind, DEFAULT_DPI, PlotFormat, PlotSpec, PlotStyle, Series},
    typst::{TypstExporter, TypstOptions, TypstPdfStandard, compose::PT_PER_MM},
};
use segul_core::stats::align_report::AlignReport;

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

/// Figure options. Summary classes write their charts to `<output>/plots`.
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

    /// Export the first tree in a file. labels maps original tip names to
    /// display names. The input tree is unchanged. output must be a new file.
    #[pyo3(signature = (tree, output, *, width_mm=85.0, labels=None))]
    fn export_tree(
        &self,
        tree: PathBuf,
        output: PathBuf,
        width_mm: f64,
        labels: Option<HashMap<String, String>>,
    ) -> PyResult<()> {
        let width = figure_width(width_mm)?;
        let view = TreeView::new(parse_tree_file(&tree, TreeFmt::Auto).map_err(to_py_err)?);
        let mut scene = TreeScene::from_view(&view, TreeScale::Length);
        if let Some(labels) = labels {
            for tip in &mut scene.tips {
                if let [span] = tip.label.as_mut_slice()
                    && let Some(name) = labels.get(&span.text)
                {
                    span.text.clone_from(name);
                }
            }
        }
        // Use the same type and spacing as SEGUI's single-column tree.
        let style = TreeFigureStyle {
            width_pt: Some(width),
            row_pt: 15.0,
            tip_size_pt: 9.0,
            node_label_size_pt: 7.2,
            branch_width_pt: 0.9,
            axis: if view.has_lengths() {
                TreeAxisKind::ScaleBar
            } else {
                TreeAxisKind::None
            },
            scale_bar_align: TreeScaleBarAlign::Center,
            ..Default::default()
        };
        let bytes = TreeFigure::new(&scene, &style)
            .render_bytes(
                &self.format,
                &self.fonts()?,
                self.typst_options().pdf_standard,
                self.style.png_scale,
            )
            .map_err(to_py_err)?;
        save_figure(&output, &bytes)
    }

    /// Export character counts across all loci in an alignment summary
    /// report. output must be a new file.
    #[pyo3(signature = (report, output, *, width_mm=85.0))]
    fn export_characters(&self, report: PathBuf, output: PathBuf, width_mm: f64) -> PyResult<()> {
        let width = figure_width(width_mm)?;
        let report = AlignReport::from_path(&report).map_err(to_py_err)?;
        let mut spec = PlotSpec::new("Characters", ChartKind::Bar, "Character", "Count");
        spec.style = self.style.clone();
        let mut counts = Vec::new();
        for (name, count) in report.chars {
            spec.categories.push(match name.as_str() {
                "-" => "- (gap)".into(),
                "?" => "? (missing)".into(),
                _ => name,
            });
            counts.push(count as f64);
        }
        spec.series.push(Series::categorical("Characters", counts));
        let options = TypstOptions {
            width_pt: Some(width),
            // Standalone charts in SEGUI use an 8:5 aspect ratio.
            height_pt: Some(width * 0.625),
            ..self.typst_options()
        };
        let bytes = TypstExporter::new(&spec)
            .with_options(options)
            .render_bytes(&self.format, &self.fonts()?)
            .map_err(to_py_err)?;
        save_figure(&output, &bytes)
    }
}

fn figure_width(mm: f64) -> PyResult<f64> {
    let points = mm * PT_PER_MM;
    if !points.is_finite() || points <= 0.0 {
        return Err(PyValueError::new_err(
            "width_mm must be positive and finite",
        ));
    }
    Ok(points)
}

fn save_figure(output: &Path, bytes: &[u8]) -> PyResult<()> {
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    File::create_new(output)?.write_all(bytes)?;
    Ok(())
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
