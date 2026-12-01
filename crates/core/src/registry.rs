use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Png,
    Jpeg,
    Webp,
    Jxl,
    Pdf,
    Docx,
    Doc,
    Odt,
    Rtf,
    Pptx,
    Markdown,
    Html,
    Csv,
    Tsv,
    Json,
    Yaml,
    Toml,
    Xml,
    Xlsx,
    Zip,
    SevenZ,
    Tar,
    Tgz,
    Txz,
    Gz,
    Extract,
    Folder,
    Tiff,
    Txt,
    Mp4,
    Mov,
    Mkv,
    Avi,
    Webm,
    Wmv,
    Flv,
    Mpeg,
    Ts,
    Gif,
    Mp3,
    Wav,
    Flac,
    Aac,
    M4a,
    Alac,
    Ogg,
    Opus,
    Aiff,
    Wma,
    Frames,
    Dwg,
    Dxf,
    Raw,
    Psd,
    Heic,
    Avif,
    Bmp,
    Tga,
}
impl Format {
    pub const MEDIA: [Self; 21] = [
        Self::Mp4,
        Self::Mov,
        Self::Mkv,
        Self::Avi,
        Self::Webm,
        Self::Wmv,
        Self::Flv,
        Self::Mpeg,
        Self::Ts,
        Self::Gif,
        Self::Mp3,
        Self::Wav,
        Self::Flac,
        Self::Aac,
        Self::M4a,
        Self::Alac,
        Self::Ogg,
        Self::Opus,
        Self::Aiff,
        Self::Wma,
        Self::Frames,
    ];
    pub const ARCHIVES: [Self; 6] = [
        Self::Zip,
        Self::SevenZ,
        Self::Tar,
        Self::Tgz,
        Self::Txz,
        Self::Gz,
    ];
    pub fn is_document(self) -> bool {
        matches!(
            self,
            Self::Docx
                | Self::Doc
                | Self::Odt
                | Self::Rtf
                | Self::Pptx
                | Self::Markdown
                | Self::Html
                | Self::Txt
        )
    }
    pub const DATA: [Self; 7] = [
        Self::Csv,
        Self::Tsv,
        Self::Json,
        Self::Yaml,
        Self::Toml,
        Self::Xml,
        Self::Xlsx,
    ];
    pub fn is_data(self) -> bool {
        Self::DATA.contains(&self)
    }
    pub fn is_archive(self) -> bool {
        Self::ARCHIVES.contains(&self)
    }
    pub fn is_media(self) -> bool {
        Self::MEDIA.contains(&self)
    }
    pub fn is_video(self) -> bool {
        matches!(
            self,
            Self::Mp4
                | Self::Mov
                | Self::Mkv
                | Self::Avi
                | Self::Webm
                | Self::Wmv
                | Self::Flv
                | Self::Mpeg
                | Self::Ts
                | Self::Gif
        )
    }
    pub fn is_audio(self) -> bool {
        self.is_media() && !self.is_video() && self != Self::Frames
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::Dwg => "dwg",
            Self::Dxf => "dxf",
            Self::Raw => "raw",
            Self::Psd => "psd",
            Self::Heic => "heic",
            Self::Avif => "avif",
            Self::Bmp => "bmp",
            Self::Tga => "tga",
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Jxl => "jxl",
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Doc => "doc",
            Self::Odt => "odt",
            Self::Rtf => "rtf",
            Self::Pptx => "pptx",
            Self::Markdown => "md",
            Self::Html => "html",
            Self::Csv => "csv",
            Self::Tsv => "tsv",
            Self::Json => "json",
            Self::Yaml => "yaml",
            Self::Toml => "toml",
            Self::Xml => "xml",
            Self::Xlsx => "xlsx",
            Self::Zip => "zip",
            Self::SevenZ => "7z",
            Self::Tar => "tar",
            Self::Tgz => "tar.gz",
            Self::Txz => "tar.xz",
            Self::Gz => "gz",
            Self::Extract => "extract",
            Self::Folder => "folder",
            Self::Tiff => "tiff",
            Self::Txt => "txt",
            Self::Mp4 => "mp4",
            Self::Mov => "mov",
            Self::Mkv => "mkv",
            Self::Avi => "avi",
            Self::Webm => "webm",
            Self::Wmv => "wmv",
            Self::Flv => "flv",
            Self::Mpeg => "mpeg",
            Self::Ts => "ts",
            Self::Gif => "gif",
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Aac => "aac",
            Self::M4a => "m4a",
            Self::Alac => "m4a",
            Self::Ogg => "ogg",
            Self::Opus => "opus",
            Self::Aiff => "aiff",
            Self::Wma => "wma",
            Self::Frames => "frames",
        }
    }
    pub fn parse(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "dwg" => Ok(Self::Dwg),
            "dxf" => Ok(Self::Dxf),
            "raw" | "dng" | "cr2" | "cr3" | "nef" | "nrw" | "arw" | "raf" | "orf" | "rw2"
            | "pef" | "srw" => Ok(Self::Raw),
            "psd" => Ok(Self::Psd),
            "heic" | "heif" => Ok(Self::Heic),
            "avif" => Ok(Self::Avif),
            "bmp" => Ok(Self::Bmp),
            "tga" => Ok(Self::Tga),
            "png" => Ok(Self::Png),
            "jpg" | "jpeg" => Ok(Self::Jpeg),
            "webp" => Ok(Self::Webp),
            "jxl" => Ok(Self::Jxl),
            "pdf" => Ok(Self::Pdf),
            "docx" => Ok(Self::Docx),
            "doc" => Ok(Self::Doc),
            "odt" => Ok(Self::Odt),
            "rtf" => Ok(Self::Rtf),
            "pptx" => Ok(Self::Pptx),
            "md" | "markdown" => Ok(Self::Markdown),
            "html" | "htm" => Ok(Self::Html),
            "csv" => Ok(Self::Csv),
            "tsv" => Ok(Self::Tsv),
            "json" => Ok(Self::Json),
            "yaml" | "yml" => Ok(Self::Yaml),
            "toml" => Ok(Self::Toml),
            "xml" => Ok(Self::Xml),
            "xlsx" => Ok(Self::Xlsx),
            "zip" => Ok(Self::Zip),
            "7z" | "seven_z" | "sevenz" => Ok(Self::SevenZ),
            "tar" => Ok(Self::Tar),
            "tgz" | "tar.gz" => Ok(Self::Tgz),
            "txz" | "tar.xz" => Ok(Self::Txz),
            "gz" | "gzip" => Ok(Self::Gz),
            "extract" => Ok(Self::Extract),
            "folder" => Ok(Self::Folder),
            "tif" | "tiff" => Ok(Self::Tiff),
            "txt" => Ok(Self::Txt),
            "mp4" => Ok(Self::Mp4),
            "mov" => Ok(Self::Mov),
            "mkv" => Ok(Self::Mkv),
            "avi" => Ok(Self::Avi),
            "webm" => Ok(Self::Webm),
            "wmv" => Ok(Self::Wmv),
            "flv" => Ok(Self::Flv),
            "mpeg" => Ok(Self::Mpeg),
            "ts" => Ok(Self::Ts),
            "gif" => Ok(Self::Gif),
            "mp3" => Ok(Self::Mp3),
            "wav" => Ok(Self::Wav),
            "flac" => Ok(Self::Flac),
            "aac" => Ok(Self::Aac),
            "m4a" => Ok(Self::M4a),
            "alac" => Ok(Self::Alac),
            "ogg" => Ok(Self::Ogg),
            "opus" => Ok(Self::Opus),
            "aiff" => Ok(Self::Aiff),
            "wma" => Ok(Self::Wma),
            "frames" => Ok(Self::Frames),

            _ => Err(Error::Unsupported(s.into())),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Fidelity {
    Lossless,
    LosslessReconstructible,
    Lossy,
}
#[derive(Debug, Clone, Serialize)]
pub struct Parameter {
    pub id: &'static str,
    pub min: f32,
    pub max: f32,
    pub meaning: &'static str,
}
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum OutputShape {
    File,
    Directory,
}
#[derive(Debug, Clone, Serialize)]
pub struct Capability {
    pub source: Format,
    pub target: Format,
    pub engine_id: &'static str,
    pub required_deps: &'static str,
    pub lossless_class: Fidelity,
    pub metadata: &'static str,
    pub resource_class: &'static str,
    pub animation: bool,
    pub multipage: bool,
    pub params: Vec<Parameter>,
    pub limitations: &'static str,
    pub cost: u32,
    pub output_shape: OutputShape,
}
#[derive(Debug, Clone, Serialize)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub target: &'static str,
    pub available: bool,
    pub reason: &'static str,
}
pub fn presets() -> Vec<Preset> {
    let avif = crate::external::EngineManager::default_root()
        .ok()
        .is_some_and(|root| {
            crate::specialty::available(&crate::external::EngineManager::new(root))
        });
    vec![
        Preset {
            id: "photos-jpeg",
            name: "Photo · JPEG",
            target: "jpeg",
            available: true,
            reason: "Transparency is flattened onto white; lossy",
        },
        Preset {
            id: "photos-png",
            name: "Archive · PNG",
            target: "png",
            available: true,
            reason: "Pixel lossless; file size may increase",
        },
        Preset {
            id: "photos-webp",
            name: "Kompakt · WebP",
            target: "webp",
            available: true,
            reason: "8 bit; quality or lossless mode",
        },
        Preset {
            id: "photos-avif",
            name: "AVIF",
            target: "avif",
            available: avif,
            reason: if avif {
                "8-bit AVIF; quality setting controls compression"
            } else {
                "Photo runtime is missing"
            },
        },
    ]
}
#[derive(Debug, Clone)]
pub struct Registry {
    pub capabilities: Vec<Capability>,
}
impl Default for Registry {
    fn default() -> Self {
        use Fidelity::*;
        use Format::*;
        let mut r = Self {
            capabilities: Vec::new(),
        };
        for a in [Png, Jpeg, Webp, Jxl] {
            r.add(a, Tiff, "raster", "image 0.25 TIFF", Lossless, 4);
        }
        for b in [Png, Jpeg, Webp, Jxl, Pdf] {
            r.add(
                Tiff,
                b,
                if b == Pdf { "pdf" } else { "raster" },
                "image 0.25 TIFF",
                if matches!(b, Jpeg | Pdf) {
                    Lossy
                } else {
                    Lossless
                },
                4,
            );
        }
        for source in Format::ARCHIVES.into_iter().chain([Folder]) {
            for target in Format::ARCHIVES.into_iter().chain([Extract]) {
                if source == Folder && !matches!(target, Zip | SevenZ) {
                    continue;
                }
                r.add(
                    source,
                    target,
                    "archive",
                    "zip/sevenz-rust2/tar/flate2/lzma-rust2 (pure Rust)",
                    Lossless,
                    3,
                );
                if let Some(c) = r.capabilities.last_mut() {
                    c.output_shape = if target == Extract {
                        OutputShape::Directory
                    } else {
                        OutputShape::File
                    };
                    c.limitations = "Links skipped with warning; 8 GiB total, 2 GiB/entry, 100000 entries, ratio 1000; no encrypted archives; GZIP target needs exactly one regular file; GZIP does not preserve its filename; PAX TAR extended metadata unsupported";
                }
            }
        }
        for (a, b) in [
            (Csv, Json),
            (Json, Csv),
            (Json, Yaml),
            (Yaml, Json),
            (Json, Toml),
            (Toml, Json),
            (Yaml, Toml),
            (Toml, Yaml),
            (Xml, Json),
            (Csv, Xlsx),
            (Xlsx, Csv),
            (Csv, Tsv),
            (Tsv, Csv),
        ] {
            r.add(
                a,
                b,
                "data",
                "csv/serde_yaml_ng/toml/quick-xml/calamine/rust_xlsxwriter",
                if matches!((a, b), (Json, Csv) | (Xml, Json) | (Xlsx, Csv)) {
                    Lossy
                } else {
                    Lossless
                },
                3,
            );
            if let Some(c) = r.capabilities.last_mut() {
                c.limitations = "UTF-8. Direct pairs only. CSV strings/unique headers; JSON→CSV nested: reject/flatten/json_cells. TOML rejects null/non-object root. XML @attributes/#text, no DTD. XLSX selected sheet values; formulas/styles lost. Structured data 64 MiB.";
                c.params = vec![
                    Parameter {
                        id: "nested",
                        min: 0.,
                        max: 2.,
                        meaning: "JSON→CSV: reject / flatten / json_cells",
                    },
                    Parameter {
                        id: "sheet",
                        min: 0.,
                        max: 0.,
                        meaning: "XLSX sheet name; default first sheet",
                    },
                ];
            }
        }
        r.add(
            Txt,
            Pdf,
            "text_pdf",
            "lopdf + embedded Noto Sans (OFL-1.1)",
            Lossy,
            1,
        );
        if let Some(c) = r.capabilities.last_mut() {
            c.limitations = "UTF-8 text ≤8 MiB, 1000 A4 pages; Noto Sans glyphs only, no complex shaping; Unicode text verified";
            c.params.clear();
        }
        r.add(Pdf, Pdf, "pdf_tools", "lopdf 0.38", Lossless, 1);
        for (a, b) in [
            (Jpeg, Png),
            (Jpeg, Jpeg),
            (Png, Jpeg),
            (Webp, Png),
            (Webp, Jpeg),
        ] {
            r.add(
                a,
                b,
                "raster",
                "image 0.25",
                if b == Jpeg { Lossy } else { Lossless },
                1,
            );
        }
        r.add(Png, Webp, "webp", "libwebp-sys 0.14.4", Lossless, 2);
        for a in [Png, Jpeg] {
            r.add(
                a,
                Pdf,
                "pdf",
                "lopdf 0.38",
                if a == Png { Lossy } else { Lossless },
                1,
            );
            r.add(
                a,
                Jxl,
                "jxl",
                "libjxl 0.12.0",
                if a == Jpeg {
                    LosslessReconstructible
                } else {
                    Lossless
                },
                4,
            );
        }
        for b in [Png, Jpeg] {
            r.add(
                Jxl,
                b,
                "jxl",
                "libjxl 0.12.0; image 0.25",
                if b == Jpeg {
                    LosslessReconstructible
                } else {
                    Lossless
                },
                3,
            );
        }
        r
    }
}
impl Registry {
    #[allow(clippy::too_many_arguments)] // Compact, declarative registration table.
    fn add(
        &mut self,
        source: Format,
        target: Format,
        engine_id: &'static str,
        required_deps: &'static str,
        lossless_class: Fidelity,
        cost: u32,
    ) {
        let mut params = match target {
            Format::Jxl => vec![
                Parameter {
                    id: "effort",
                    min: 1.0,
                    max: 9.0,
                    meaning: "Encoding effort; does not change quality",
                },
                Parameter {
                    id: "quality",
                    min: 1.0,
                    max: 100.0,
                    meaning: "Lossy: distance=(100-quality)/10, minimum 0.1",
                },
            ],
            Format::Jpeg | Format::Webp => vec![Parameter {
                id: "quality",
                min: 1.0,
                max: 100.0,
                meaning: "Lossy encoding quality",
            }],
            Format::Pdf => vec![Parameter {
                id: "dpi",
                min: 10.0,
                max: 2400.0,
                meaning: "Page size: pixels × 72 / DPI; default 96",
            }],
            _ => vec![],
        };
        if matches!(target, Format::Webp | Format::Jxl) {
            params.push(Parameter {
                id: "lossless",
                min: 0.0,
                max: 1.0,
                meaning: "Pixel equality verified; WebP 8 bit; file size may increase",
            });
        }
        if target == Format::Jxl {
            params.push(Parameter{id:"jxl_mode",min:0.0,max:2.0,meaning:"reconstruction (JPEG bytes), pixel_lossless (distance 0), lossy (quality). PNG reconstruction defaults to lossy quality mode"});
        }
        if matches!(
            source,
            Format::Png | Format::Jpeg | Format::Webp | Format::Jxl | Format::Tiff
        ) && matches!(
            target,
            Format::Png | Format::Jpeg | Format::Webp | Format::Jxl | Format::Tiff
        ) {
            params.push(Parameter{id:"metadata",min:0.,max:1.,meaning:"keep/strip ICC + EXIF (orientation normalized); TIFF ICC only, XMP not preserved; reconstruction retains original"});
        }
        self.capabilities.push(Capability{source,target,engine_id,required_deps,lossless_class,
            metadata:if source==Format::Jpeg && (target==Format::Jxl || target==Format::Pdf) {"JPEG bitstream preserved; JXL only in reconstruction mode"}else{"Optional keep/strip: ICC + EXIF orientation normalized; TIFF ICC only; XMP not retained"},
            resource_class:"Configurable decoded memory budget (default 1 GiB); 512 MiB input; codec thread budget CPU / active workers",animation:false,multipage:target==Format::Pdf,params,
            output_shape:OutputShape::File,limitations:"Static images; HDR/CMYK and animation rejected. JPEG white background; WebP/JPEG 8 bit. JXL to JPEG is lossy without reconstruction.",cost});
    }
    pub fn targets(&self, source: Format) -> Vec<Format> {
        if source.is_data() || source == Format::Folder {
            return self
                .capabilities
                .iter()
                .filter(|c| c.source == source)
                .map(|c| c.target)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
        }
        self.capabilities
            .iter()
            .map(|c| c.target)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|&t| t != source && self.path(source, t).is_ok())
            .collect()
    }
    pub fn path(&self, source: Format, target: Format) -> Result<Vec<Capability>> {
        if let Some(c) = self
            .capabilities
            .iter()
            .find(|c| c.source == source && c.target == target)
        {
            return Ok(vec![c.clone()]);
        }
        let mut frontier = vec![(
            0u32,
            0u32,
            Vec::<Capability>::new(),
            source,
            BTreeSet::from([source]),
        )];
        let mut best = std::collections::BTreeMap::from([(source, (0u32, 0u32, 0usize))]);
        while !frontier.is_empty() {
            frontier.sort_by_key(|(loss, cost, path, _, _)| (*loss, *cost, path.len()));
            let (loss, cost, path, at, seen) = frontier.remove(0);
            if best
                .get(&at)
                .is_some_and(|score| *score < (loss, cost, path.len()))
            {
                continue;
            }
            if at == target && !path.is_empty() {
                return Ok(path);
            }
            for c in self.capabilities.iter().filter(|c| {
                c.source == at
                    && !matches!(c.engine_id, "cad" | "specialty_photo")
                    && !seen.contains(&c.target)
                    && (c.output_shape == OutputShape::File || c.target == target)
            }) {
                let score = (
                    loss + u32::from(c.lossless_class == Fidelity::Lossy),
                    cost + c.cost,
                    path.len() + 1,
                );
                if best.get(&c.target).is_some_and(|old| *old <= score) {
                    continue;
                }
                best.insert(c.target, score);
                let mut p = path.clone();
                p.push(c.clone());
                let mut s = seen.clone();
                s.insert(c.target);
                frontier.push((
                    loss + u32::from(c.lossless_class == Fidelity::Lossy),
                    cost + c.cost,
                    p,
                    c.target,
                    s,
                ));
            }
        }
        Err(Error::Unsupported(format!("{source:?} → {target:?}")))
    }
}
