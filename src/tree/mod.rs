//! Phylogenetic tree tasks.

mod collapse;
mod convert;
mod distance;
mod infer;
mod rename;
mod summary;

use std::path::{Path, PathBuf};

use pyo3::{exceptions::PyValueError, prelude::*};
use segul_core::{
    core::tree::{
        estimate::RootingMethod,
        summary::{BurninSpec, RootedMode},
    },
    parser::tree::{TreeFileFinder, TreeFmt},
    writer::tree::TreeWriteOptions,
};

use crate::common::to_py_err;
use collapse::TreeCollapse;
use convert::TreeConversion;
use distance::TreeDistance;
use infer::TreeInference;
use rename::TreeRenaming;
use summary::TreeSummary;

const TREE_INPUT_FMT_ERR: &str = "Invalid tree input format. \
    Valid options: 'auto', 'newick', 'enewick', 'nexus', 'phyloxml', 'nexml'";
const TREE_OUTPUT_FMT_ERR: &str = "Invalid tree output format. \
    Valid options: 'newick', 'enewick', 'nexus', 'phyloxml', 'nexml'";

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<TreeCollapse>()?;
    m.add_class::<TreeConversion>()?;
    m.add_class::<TreeDistance>()?;
    m.add_class::<TreeInference>()?;
    m.add_class::<TreeRenaming>()?;
    m.add_class::<TreeSummary>()?;
    Ok(())
}

fn find_trees(dir: &Path, input_fmt: &TreeFmt) -> PyResult<Vec<PathBuf>> {
    TreeFileFinder::new(dir).find(input_fmt).map_err(to_py_err)
}

fn write_options(translate: bool, strip_annotations: bool, gzip: bool) -> TreeWriteOptions {
    TreeWriteOptions {
        use_translate: translate,
        write_annotations: !strip_annotations,
        gzip,
        ..Default::default()
    }
}

fn rooted_mode(rooted: Option<bool>) -> RootedMode {
    match rooted {
        Some(true) => RootedMode::Rooted,
        Some(false) => RootedMode::Unrooted,
        None => RootedMode::Auto,
    }
}

fn rooting_method(outgroup: Option<Vec<String>>, midpoint: bool) -> PyResult<RootingMethod> {
    match (outgroup, midpoint) {
        (Some(_), true) => Err(PyValueError::new_err(
            "Use either `outgroup` or `midpoint`, not both.",
        )),
        (Some(taxa), false) => Ok(RootingMethod::Outgroup(taxa)),
        (None, true) => Ok(RootingMethod::Midpoint),
        (None, false) => Ok(RootingMethod::None),
    }
}

/// Parse a burn-in given as a number or text, such as `100`, `0.1`, or `'10%'`.
fn parse_burnin(burnin: Option<&Bound<'_, PyAny>>) -> PyResult<BurninSpec> {
    match burnin {
        Some(value) => value.str()?.to_str()?.parse().map_err(to_py_err),
        None => Ok(BurninSpec::default()),
    }
}
