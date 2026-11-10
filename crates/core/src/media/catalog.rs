use crate::{Capability, Error, Fidelity, Format, Parameter, Registry, Result, external::*};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    sync::{Mutex, atomic::AtomicBool},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
static DISCOVERY: Mutex<()> = Mutex::new(());
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub encoders: BTreeSet<String>,
    pub muxers: BTreeSet<String>,
    pub hardware: BTreeMap<String, bool>,
    pub fingerprint: String,
    pub checked: u64,
}
impl Catalog {
    pub fn discover(manager: &EngineManager, cancel: &AtomicBool) -> Result<Self> {
        let _guard = DISCOVERY
            .lock()
            .map_err(|_| Error::Input("Media discovery lock".into()))?;
        let exe = manager.require(EngineId::Ffmpeg)?;
        manager.require(EngineId::Ffprobe)?;
        let meta = fs::metadata(&exe)?;
        let fingerprint = format!("{}:{}:{:?}", exe.display(), meta.len(), meta.modified()?);
        let cache = manager.root.join("media-capabilities.json");
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |n| n.as_secs());
        if let Ok(meta) = fs::metadata(&cache)
            && meta.len() < 1024 * 1024
            && let Ok(data) = fs::read(&cache)
            && let Ok(c) = serde_json::from_slice::<Self>(&data)
            && c.fingerprint == fingerprint
            && now.saturating_sub(c.checked) < 86400
        {
            return Ok(c);
        }
        let query = |flag: &str| -> Result<String> {
            let mut s = ProcessSpec::new(exe.clone());
            s.args = ["-hide_banner", flag].map(Into::into).into();
            s.output_limit = 1024 * 1024;
            s.timeout = Duration::from_secs(15);
            Ok(String::from_utf8_lossy(&run_process(&s, cancel, &|_| {})?.stdout).into_owned())
        };
        let text = query("-encoders")?;
        let mut encoders = BTreeSet::new();
        for line in text.lines() {
            let parts = line.split_whitespace().collect::<Vec<_>>();
            if parts.len() > 1
                && parts[0].len() == 6
                && matches!(parts[0].as_bytes()[0], b'V' | b'A' | b'S')
            {
                encoders.insert(parts[1].into());
            }
        }
        let mut muxers = BTreeSet::new();
        for line in query("-muxers")?.lines() {
            let p = line.split_whitespace().collect::<Vec<_>>();
            if p.len() > 1 && p[0].contains('E') {
                for name in p[1].split(',') {
                    muxers.insert(name.into());
                }
            }
        }
        let mut hardware = BTreeMap::new();
        for encoder in [
            "h264_nvenc",
            "hevc_nvenc",
            "av1_nvenc",
            "h264_qsv",
            "hevc_qsv",
            "av1_qsv",
            "h264_amf",
            "hevc_amf",
            "av1_amf",
        ] {
            if !encoders.contains(encoder) {
                continue;
            }
            let mut s = ProcessSpec::new(exe.clone());
            s.timeout = Duration::from_secs(8);
            s.output_limit = 65536;
            s.args = [
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=size=128x128:rate=1",
                "-frames:v",
                "1",
                "-an",
                "-threads",
                "1",
                "-c:v",
                encoder,
                "-f",
                "null",
                "-",
            ]
            .map(Into::into)
            .into();
            match run_process(&s, cancel, &|_| {}) {
                Ok(_) => {
                    hardware.insert(encoder.into(), true);
                }
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(_) => {
                    encoders.remove(encoder);
                    hardware.insert(encoder.into(), false);
                }
            }
        }
        let c = Self {
            encoders,
            muxers,
            hardware,
            fingerprint,
            checked: now,
        };
        fs::create_dir_all(&manager.root)?;
        let mut temp = tempfile::NamedTempFile::new_in(&manager.root)?;
        temp.write_all(&serde_json::to_vec(&c).map_err(|e| Error::Input(e.to_string()))?)?;
        temp.persist(cache).map_err(|e| Error::Io(e.error))?;
        Ok(c)
    }
    pub fn supports(&self, to: Format) -> bool {
        let Some(p) = profile(to) else {
            return false;
        };
        self.muxers.contains(p.muxer)
    }
}
pub struct Profile {
    pub muxer: &'static str,
    pub video: &'static str,
    pub audio: &'static str,
}
pub fn profile(f: Format) -> Option<Profile> {
    use Format::*;
    let (muxer, video, audio) = match f {
        Mp4 => ("mp4", "libx264", "aac"),
        Mov => ("mov", "libx264", "aac"),
        Mkv => ("matroska", "libx264", "aac"),
        Avi => ("avi", "mpeg4", "libmp3lame"),
        Webm => ("webm", "libvpx-vp9", "libopus"),
        Wmv => ("asf", "wmv2", "wmav2"),
        Flv => ("flv", "flv", "libmp3lame"),
        Mpeg => ("mpeg", "mpeg2video", "mp2"),
        Ts => ("mpegts", "libx264", "aac"),
        Gif => ("gif", "gif", ""),
        Mp3 => ("mp3", "", "libmp3lame"),
        Wav => ("wav", "", "pcm_s16le"),
        Flac => ("flac", "", "flac"),
        Aac => ("adts", "", "aac"),
        M4a => ("ipod", "", "aac"),
        Alac => ("ipod", "", "alac"),
        Ogg => ("ogg", "", "libvorbis"),
        Opus => ("opus", "", "libopus"),
        Aiff => ("aiff", "", "pcm_s16be"),
        Wma => ("asf", "", "wmav2"),
        Frames => ("image2", "png", ""),
        _ => return None,
    };
    Some(Profile {
        muxer,
        video,
        audio,
    })
}
impl Registry {
    pub fn with_media(manager: &EngineManager, cancel: &AtomicBool) -> Result<Self> {
        let mut r = Self::default();
        let c = Catalog::discover(manager, cancel)?;
        for source in Format::MEDIA.into_iter().filter(|f| *f != Format::Frames) {
            for target in Format::MEDIA {
                if !c.supports(target)
                    || source.is_audio() && (target.is_video() || target == Format::Frames)
                {
                    continue;
                }
                r.capabilities.push(Capability{source,target,engine_id:"ffmpeg",required_deps:"FFmpeg + FFprobe (external processes)",lossless_class:if matches!(target,Format::Wav|Format::Flac|Format::Alac|Format::Aiff){Fidelity::Lossless}else{Fidelity::Lossy},metadata:"keep/strip; incompatible subtitles omitted with notice",resource_class:"1 heavy video job; codec thread budget CPU / active workers",animation:true,multipage:target==Format::Frames,params:vec![Parameter{id:"crf",min:0.0,max:63.0,meaning:"Video CRF: H.264/H.265 0–51, AV1/VP9 0–63; lower values mean higher quality"},Parameter{id:"audio_bitrate_kbps",min:8.0,max:1536.0,meaning:"Lossy audio kbps; codec limits are also validated"}],output_shape:if target==Format::Frames{crate::OutputShape::Directory}else{crate::OutputShape::File},limitations:"Remux depends on compatible codecs/container. Lossy-to-lossless does not recover lost information. Frames limit: 10000.",cost:8});
            }
        }
        Ok(r)
    }
    pub fn media_targets(&self, info: &super::MediaInfo, catalog: &Catalog) -> Vec<Format> {
        Format::MEDIA
            .into_iter()
            .filter(|f| {
                self.capabilities
                    .iter()
                    .any(|c| Some(c.source) == info.detected_format().ok() && c.target == *f)
                    && catalog.supports(*f)
                    && super::plan(info, *f, &super::MediaOptions::default(), catalog).is_ok()
            })
            .collect()
    }
}
