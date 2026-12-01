mod media_args;
mod pdf_args;
mod profile_args;
use clap::{Args, Parser, Subcommand, ValueEnum};
use convertine_core::*;
use std::{path::PathBuf, sync::atomic::AtomicBool};
static CANCELLED: AtomicBool = AtomicBool::new(false);
fn default_batch_jobs(available_cores: usize) -> usize {
    available_cores.clamp(1, 2)
}

#[derive(Parser)]
#[command(
    name = "convertine",
    version,
    about = "File conversion with verified outputs"
)]
struct Cli {
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Optional engines: on-demand inventory, pinned download info, explicit installation.
    Engines {
        #[command(subcommand)]
        action: EngineCommand,
    },
    Profiles {
        #[command(subcommand)]
        action: profile_args::ProfileCommand,
    },
    Extract {
        file: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
    Convert {
        file: PathBuf,
        #[arg(long, required_unless_present = "profile")]
        to: Option<String>,
        #[arg(long, conflicts_with_all = ["to","quality","effort","dpi","lossless","jxl_mode","nested","sheet","pages","media_mode","codec","crf","bitrate","resolution","fps","audio_codec","audio_bitrate","sample_rate","channels","audio_stream","no_subtitles","strip_metadata","loudness","frame_fps","frame_interval","frames_jpeg"])]
        profile: Option<String>,
        #[command(flatten)]
        tune: Tune,
        #[arg(long)]
        output: Option<PathBuf>,
        #[arg(long, value_enum, conflicts_with = "profile")]
        conflict: Option<Policy>,
    },
    Batch {
        dir: PathBuf,
        #[arg(long, required = true)]
        to: String,
        #[arg(long)]
        output: Option<PathBuf>,
        #[arg(long)]
        recursive: bool,
        #[arg(long)]
        keep_structure: bool,
        #[arg(long, default_value_t = default_batch_jobs(std::thread::available_parallelism().map_or(1,usize::from)))]
        jobs: usize,
    },
    Formats {
        file: Option<PathBuf>,
    },
    VerifyJxl {
        file: PathBuf,
    },
    /// Combines PNG/JPEG files into one PDF in the given order.
    Pdf {
        #[command(subcommand)]
        action: Option<pdf_args::PdfCommand>,
        #[arg(required = false)]
        files: Vec<PathBuf>,
        #[arg(long)]
        output: Option<PathBuf>,
        #[arg(long, default_value_t = 96.0)]
        dpi: f32,
    },
}
#[derive(Subcommand)]
enum EngineCommand {
    List,
    Info {
        engine: String,
    },
    Install {
        engine: String,
        #[arg(long)]
        accept_license: bool,
    },
    /// Install the missing Windows setup engines in the current user's data folder.
    InstallMissing {
        #[arg(long)]
        accept_license: bool,
    },
}
#[derive(Args)]
struct Tune {
    #[arg(long, value_enum, default_value = "reject")]
    nested: Nested,
    #[arg(long)]
    sheet: Option<String>,
    #[arg(long, default_value = "")]
    pages: String,
    #[command(flatten)]
    media: media_args::MediaArgs,
    #[arg(long)]
    lossless: bool,
    #[arg(long, default_value_t = 85)]
    quality: u8,
    #[arg(long, default_value_t = 7)]
    effort: u8,
    #[arg(long, value_enum, default_value = "reconstruction")]
    jxl_mode: Mode,
    #[arg(long, default_value_t = 96.0)]
    dpi: f32,
}
#[derive(Clone, Copy, ValueEnum)]
enum Nested {
    Reject,
    Flatten,
    JsonCells,
}
impl From<Nested> for data::NestedStrategy {
    fn from(n: Nested) -> Self {
        match n {
            Nested::Reject => Self::Reject,
            Nested::Flatten => Self::Flatten,
            Nested::JsonCells => Self::JsonCells,
        }
    }
}
#[derive(Clone, Copy, ValueEnum)]
enum Policy {
    Skip,
    Overwrite,
    Rename,
}
#[derive(Clone, Copy, ValueEnum)]
enum Mode {
    Reconstruction,
    PixelLossless,
    Lossy,
}
impl From<Tune> for Options {
    fn from(t: Tune) -> Self {
        Self {
            output_stem: None,
            lossless: t.lossless,
            quality: t.quality,
            effort: t.effort,
            dpi: t.dpi,
            metadata: if t.media.strip_metadata {
                metadata::MetadataMode::Strip
            } else {
                metadata::MetadataMode::Keep
            },
            media: t.media.options(),
            data: data::DataOptions {
                nested: t.nested.into(),
                sheet: t.sheet,
            },
            pdf: pdf::PdfOptions::default(),
            jxl_mode: match t.jxl_mode {
                Mode::Reconstruction => JxlMode::Reconstruction,
                Mode::PixelLossless => JxlMode::PixelLossless,
                Mode::Lossy => JxlMode::Lossy,
            },
        }
    }
}
fn output_default(input: &std::path::Path) -> PathBuf {
    input
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join(DEFAULT_OUTPUT_DIR)
}
fn error_code(e: &Error) -> u8 {
    match e {
        Error::Io(e) if e.to_string() == "Cancelled" => 7,
        Error::Input(e) if e == "Cancelled" => 7,
        Error::Usage(_) => 2,
        Error::Unsupported(_) => 3,
        Error::Input(_) | Error::Limit(_) | Error::Verification(_) => 4,
        Error::Io(_) | Error::Database(_) => 6,
        Error::Cancelled => 7,
    }
}
fn print_conversion(r: &Conversion, json: bool) -> Result<()> {
    if json {
        println!(
            "{}",
            serde_json::to_string(r).map_err(|e| Error::Usage(e.to_string()))?
        );
    } else {
        println!(
            "{} → {} bytes | {}\n{}",
            r.input_bytes,
            r.output_bytes,
            r.output.display(),
            r.message
        );
    }
    Ok(())
}
fn run(cli: &Cli) -> Result<u8> {
    match &cli.command {
        Command::Profiles { action } => {
            action.run()?;
        }
        Command::Engines { action } => {
            use convertine_core::external::{EngineId, EngineManager, manifest};
            let manager = EngineManager::new(EngineManager::default_root()?);
            let value = match action {
                EngineCommand::InstallMissing { accept_license } => {
                    if !accept_license {
                        return Err(Error::Usage(
                            "Engine licenses must be accepted in setup".into(),
                        ));
                    }
                    let mut failures = Vec::new();
                    for id in [
                        EngineId::Libredwg,
                        EngineId::Heic,
                        EngineId::Pdfium,
                        EngineId::Ffmpeg,
                        EngineId::Pandoc,
                    ] {
                        let present = if id == EngineId::Ffmpeg {
                            manager.resolve(id)?.is_some()
                                && manager.resolve(EngineId::Ffprobe)?.is_some()
                        } else {
                            manager.resolve(id)?.is_some()
                        };
                        if !present
                            && let Err(error) = manager.install(id, true, &CANCELLED, &|_, _| {})
                        {
                            failures.push(format!("{}: {error}", id.name()));
                        }
                    }
                    if !failures.is_empty() {
                        return Err(Error::Input(failures.join("\n")));
                    }
                    Ok(serde_json::json!({"success": true}))
                }
                EngineCommand::List => serde_json::to_value(manager.inventory(&CANCELLED)?),
                EngineCommand::Info { engine } => {
                    serde_json::to_value(manifest(EngineId::parse(engine)?)?)
                }
                EngineCommand::Install {
                    engine,
                    accept_license,
                } => {
                    let id = EngineId::parse(engine)?;
                    let pin = manifest(id)?;
                    if !cli.json {
                        eprintln!(
                            "{} {} | {}\n{}",
                            id.name(),
                            pin.version,
                            pin.license,
                            pin.license_url
                        );
                    }
                    let path = manager.install(id, *accept_license, &CANCELLED, &|_, _| {})?;
                    serde_json::to_value(
                        serde_json::json!({"installed":id,"path":path,"sha256":pin.sha256}),
                    )
                }
            }
            .map_err(|e| Error::Input(e.to_string()))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&value).map_err(|e| Error::Input(e.to_string()))?
            );
        }
        Command::Formats { file } => {
            let manager = external::EngineManager::new(external::EngineManager::default_root()?);
            let info = file.as_ref().map(|p| inspect(p)).transpose()?;
            let reg = if info.as_ref().is_some_and(|i| i.format == Format::Pdf) {
                Registry::with_pdfium(&manager)
            } else if info.as_ref().is_some_and(|i| i.media.is_some()) {
                Registry::with_media(&manager, &CANCELLED)?
            } else {
                Registry::default()
            };
            let reg = reg.documents(&manager);
            let catalog = if info.as_ref().is_some_and(|i| i.media.is_some()) {
                Some(media::Catalog::discover(&manager, &CANCELLED)?)
            } else {
                None
            };
            let targets = info.as_ref().map(|i| {
                if let (Some(m), Some(c)) = (&i.media, &catalog) {
                    reg.media_targets(m, c)
                } else if i.format == Format::Pdf {
                    reg.pdf_targets()
                } else {
                    reg.targets(i.format)
                }
            });
            let v = serde_json::json!({"file":info,"targets":targets,"capabilities":reg.capabilities,"media_catalog":catalog,"presets":presets(),"notice":LOSSLESS_NOTICE,"thread_budget":{"logical_cores":logical_cores(),"single_job_threads":system_thread_budget().threads_per_job(1)?}});
            println!(
                "{}",
                serde_json::to_string_pretty(&v).map_err(|e| Error::Usage(e.to_string()))?
            );
        }
        Command::VerifyJxl { file } => {
            let v = verify_jxl(file)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&v).map_err(|e| Error::Usage(e.to_string()))?
            );
            if !cli.json {
                println!("{LOSSLESS_NOTICE}");
            }
        }
        Command::Extract { file, output } => {
            let r = archive::extract(
                file,
                output,
                Conflict::Rename,
                &archive::ArchiveLimits::default(),
                &CANCELLED,
            )?;
            println!(
                "{}",
                serde_json::json!({"output":r.output,"warnings":r.warnings})
            );
        }
        Command::Convert {
            file,
            to,
            tune,
            output,
            conflict,
            profile,
        } => {
            let options = Options {
                output_stem: None,
                lossless: tune.lossless,
                quality: tune.quality,
                effort: tune.effort,
                dpi: tune.dpi,
                metadata: if tune.media.strip_metadata {
                    metadata::MetadataMode::Strip
                } else {
                    metadata::MetadataMode::Keep
                },
                media: tune.media.options(),
                data: data::DataOptions {
                    nested: tune.nested.into(),
                    sheet: tune.sheet.clone(),
                },
                pdf: pdf::PdfOptions {
                    pages: pdf::parse_pages(&tune.pages)?,
                    ..Default::default()
                },
                jxl_mode: match tune.jxl_mode {
                    Mode::Reconstruction => JxlMode::Reconstruction,
                    Mode::PixelLossless => JxlMode::PixelLossless,
                    Mode::Lossy => JxlMode::Lossy,
                },
            };
            let mut request = Request {
                inputs: vec![file.clone()],
                to: to
                    .as_deref()
                    .map(Format::parse)
                    .transpose()?
                    .unwrap_or(Format::Png),
                options,
                output_dir: output.clone().unwrap_or_else(|| output_default(file)),
                conflict: match conflict.unwrap_or(Policy::Rename) {
                    Policy::Skip => Conflict::Skip,
                    Policy::Overwrite => Conflict::Overwrite,
                    Policy::Rename => Conflict::Rename,
                },
            };
            if let Some(name) = profile {
                request = profiles::ProfileStore::open(&profiles::ProfileStore::default_path()?)?
                    .get(name)?
                    .request(file)?;
                if let Some(output) = output {
                    request.output_dir = output.clone();
                }
            }
            print_conversion(&convert(&request, &CANCELLED)?, cli.json)?;
        }
        Command::Pdf {
            files,
            output,
            dpi,
            action,
        } => {
            if let Some(action) = action {
                let outputs = action.run(&CANCELLED)?;
                println!(
                    "{}",
                    serde_json::json!({"outputs":outputs,"notice":"PDF page count verified; document-level bookmarks and signatures not preserved"})
                );
                return Ok(0);
            }
            if files.is_empty() {
                return Err(Error::Usage(
                    "pdf merge/split/select/rotate or image inputs required".into(),
                ));
            }
            let request = Request {
                inputs: files.clone(),
                to: Format::Pdf,
                output_dir: output.clone().unwrap_or_else(|| output_default(&files[0])),
                options: Options {
                    dpi: *dpi,
                    ..Options::default()
                },
                conflict: Conflict::Rename,
            };
            print_conversion(&convert(&request, &CANCELLED)?, cli.json)?;
        }
        Command::Batch {
            dir,
            to,
            output,
            recursive,
            keep_structure,
            jobs,
        } => {
            worker_limit(*jobs)?;
            let to = Format::parse(to)?;
            let out = output
                .clone()
                .unwrap_or_else(|| dir.join(DEFAULT_OUTPUT_DIR));
            std::fs::create_dir_all(&out)?;
            let files = scan(dir, &out, *recursive)?;
            let db = tempfile_queue()?;
            let queue = Queue::open(&db.0)?;
            let manager = external::EngineManager::new(external::EngineManager::default_root()?);
            let mut skipped = 0usize;
            for input in files {
                let row = inspect_row(&input, &manager, &CANCELLED);
                if (row.error.is_none() && !row.targets.contains(&to))
                    || row
                        .error
                        .as_deref()
                        .is_some_and(|e| e.starts_with("Unsupported conversion:"))
                {
                    if CANCELLED.load(std::sync::atomic::Ordering::Acquire) {
                        return Err(Error::Cancelled);
                    }
                    skipped += 1;
                    continue;
                }
                let output_dir = distribution::batch_output(dir, &input, &out, *keep_structure)?;
                queue.enqueue(&Request {
                    inputs: vec![input],
                    to,
                    output_dir,
                    options: Options::default(),
                    conflict: Conflict::Rename,
                })?;
            }
            queue.drain_with_cancel(*jobs, &CANCELLED)?;
            let jobs = queue.list()?;
            let failed = jobs.iter().filter(|j| j.state != "done").count();
            if cli.json {
                println!(
                    "{}",
                    serde_json::json!({"jobs":jobs,"failed":failed,"skipped":skipped})
                );
            } else {
                for j in &jobs {
                    if let Some(r) = &j.result {
                        print_conversion(r, false)?;
                    }
                    if let Some(e) = &j.error {
                        eprintln!("Job {}: {e}", j.id);
                    }
                }
                println!(
                    "{} jobs, {failed} errors, {skipped} files skipped: unsupported",
                    jobs.len()
                );
            }
            if failed > 0 {
                return Ok(5);
            }
        }
    }
    Ok(0)
}
// CLI batch state is isolated from the desktop queue and removed after completion.
struct BatchDb(PathBuf);
impl Drop for BatchDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.with_extension("lock"));
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(format!("{}-wal", self.0.display()));
        let _ = std::fs::remove_file(format!("{}-shm", self.0.display()));
    }
}
fn tempfile_queue() -> Result<BatchDb> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| Error::Usage(e.to_string()))?
        .as_nanos();
    Ok(BatchDb(std::env::temp_dir().join(format!(
        "convertine-{}-{stamp}.sqlite",
        std::process::id()
    ))))
}
fn main() -> std::process::ExitCode {
    if let Err(e) =
        ctrlc::set_handler(|| CANCELLED.store(true, std::sync::atomic::Ordering::Release))
    {
        eprintln!("Could not initialize cancellation handler: {e}");
        return std::process::ExitCode::from(6);
    }
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();
    let cli = Cli::parse();
    match run(&cli) {
        Ok(c) => std::process::ExitCode::from(c),
        Err(e) => {
            let e = if CANCELLED.load(std::sync::atomic::Ordering::Acquire) {
                Error::Cancelled
            } else {
                e
            };
            let code = error_code(&e);
            if cli.json {
                eprintln!(
                    "{}",
                    serde_json::json!({"error":e.to_string(),"exit_code":code})
                );
            } else {
                eprintln!("{e}");
            }
            std::process::ExitCode::from(code)
        }
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;
    #[test]
    fn batch_default_fits_available_cores() {
        assert_eq!(default_batch_jobs(1), 1);
        assert_eq!(default_batch_jobs(2), 2);
        assert_eq!(default_batch_jobs(16), 2);
    }
    #[test]
    fn cancellation_from_read_adapter_has_cancelled_exit_code() {
        assert_eq!(
            error_code(&Error::Io(std::io::Error::other("Cancelled"))),
            7
        );
        assert_eq!(error_code(&Error::Input("Cancelled".into())), 7);
    }
    #[test]
    fn profile_does_not_silently_discard_tuning() {
        assert!(
            Cli::try_parse_from([
                "convertine",
                "convert",
                "x.png",
                "--profile",
                "Custom",
                "--quality",
                "30"
            ])
            .is_err()
        );
    }
    #[test]
    fn batch_skips_unsupported_files_with_a_count() {
        let root =
            std::env::temp_dir().join(format!("convertine-cli-review-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("table.csv"), "name,value\na,b\n").unwrap();
        std::fs::write(root.join("unsupported.bin"), [0, 255, 0, 255]).unwrap();
        let cli = Cli::try_parse_from([
            "convertine",
            "batch",
            root.to_str().unwrap(),
            "--to",
            "json",
            "--jobs",
            "1",
        ])
        .unwrap();
        assert_eq!(run(&cli).unwrap(), 0);
        std::fs::remove_dir_all(root).unwrap();
    }
}
