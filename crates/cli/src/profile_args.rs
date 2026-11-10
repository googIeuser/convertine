use clap::Subcommand;
use convertine_core::{
    Error, Result,
    profiles::{ImportPolicy, ProfileStore},
};
use std::{io::Read, path::PathBuf};
#[derive(Subcommand)]
pub enum ProfileCommand {
    List,
    Export {
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    Import {
        file: PathBuf,
        #[arg(long)]
        preview: bool,
        #[arg(long, value_enum, default_value = "reject")]
        collisions: Collisions,
        #[arg(long)]
        confirm_risks: bool,
    },
}
impl ProfileCommand {
    pub fn run(&self) -> Result<()> {
        let store = ProfileStore::open(&ProfileStore::default_path()?)?;
        match self {
            Self::List => println!(
                "{}",
                serde_json::to_string_pretty(&store.list()?)
                    .map_err(|e| Error::Input(e.to_string()))?
            ),
            Self::Export { output } => {
                let json = store.export()?;
                if let Some(p) = output {
                    std::fs::write(p, json)?;
                } else {
                    println!("{json}");
                }
            }
            Self::Import {
                file,
                preview,
                collisions,
                confirm_risks,
            } => {
                let mut json = String::new();
                std::fs::File::open(file)?
                    .take(1024 * 1024 + 1)
                    .read_to_string(&mut json)?;
                if *preview {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&store.preview_import(&json)?)
                            .map_err(|e| Error::Input(e.to_string()))?
                    );
                } else {
                    println!(
                        "{}",
                        serde_json::json!({"imported":store.import_with_policy(&json,(*collisions).into(),*confirm_risks)?})
                    );
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Collisions {
    Reject,
    Rename,
    Replace,
}
impl From<Collisions> for ImportPolicy {
    fn from(c: Collisions) -> Self {
        match c {
            Collisions::Reject => Self::Reject,
            Collisions::Rename => Self::Rename,
            Collisions::Replace => Self::ReplaceConfirmed,
        }
    }
}
