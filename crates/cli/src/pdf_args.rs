use clap::Subcommand;
use convertine_core::{Conflict, Result, pdf::*};
use std::{path::PathBuf, sync::atomic::AtomicBool};
#[derive(Subcommand)]
pub enum PdfCommand {
    Merge {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        #[arg(short, long)]
        output: PathBuf,
    },
    Split {
        file: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value = "")]
        pages: String,
    },
    Select {
        file: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        pages: String,
    },
    Rotate {
        file: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value = "")]
        pages: String,
        #[arg(long, default_value_t = 90, allow_hyphen_values = true)]
        degrees: i32,
    },
}
impl PdfCommand {
    pub fn run(&self, cancel: &AtomicBool) -> Result<Vec<PathBuf>> {
        let (inputs, output, action, pages, degrees) = match self {
            Self::Merge { files, output } => (files.clone(), output, Action::Merge, "", 0),
            Self::Split {
                file,
                output,
                pages,
            } => (vec![file.clone()], output, Action::Split, pages.as_str(), 0),
            Self::Select {
                file,
                output,
                pages,
            } => (
                vec![file.clone()],
                output,
                Action::Select,
                pages.as_str(),
                0,
            ),
            Self::Rotate {
                file,
                output,
                pages,
                degrees,
            } => (
                vec![file.clone()],
                output,
                Action::Rotate,
                pages.as_str(),
                *degrees,
            ),
        };
        convertine_core::pdf::run(
            &PdfRequest {
                inputs,
                output: output.clone(),
                action,
                pages: parse_pages(pages)?,
                degrees,
                conflict: Conflict::Rename,
            },
            cancel,
        )
    }
}
