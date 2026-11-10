mod support;
use convertine_core::{distribution::Preferences, *};

#[test]
fn applied_runtime_hardware_permission_overrides_another_settings_snapshot() {
    let store =
        profiles::ProfileStore::open(&profiles::ProfileStore::default_path().unwrap()).unwrap();
    store
        .save_preferences(&Preferences {
            hardware: true,
            ..Default::default()
        })
        .unwrap();
    Preferences::default().apply_runtime().unwrap();
    let catalog = media::Catalog {
        encoders: Default::default(),
        muxers: Default::default(),
        hardware: Default::default(),
        fingerprint: String::new(),
        checked: 0,
    };
    let options = media::MediaOptions {
        video_codec: "h264_nvenc".into(),
        ..Default::default()
    };
    let error = media::plan(
        &media::MediaInfo::default(),
        Format::Mp4,
        &options,
        &catalog,
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("Hardware encoding is disabled"),
        "{error}"
    );
    store.save_preferences(&Preferences::default()).unwrap();
    Preferences {
        hardware: true,
        ..Default::default()
    }
    .apply_runtime()
    .unwrap();
    let error = media::plan(
        &media::MediaInfo::default(),
        Format::Mp4,
        &options,
        &catalog,
    )
    .unwrap_err();
    assert!(
        !error.to_string().contains("Hardware encoding is disabled"),
        "explicit runtime permission must remain usable"
    );
}
