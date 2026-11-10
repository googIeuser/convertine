#![cfg(windows)]
use convertine_core::*;
use std::sync::atomic::AtomicBool;
#[test]
fn conversion_supports_long_input_and_output_paths() {
    let dir = tempfile::tempdir().unwrap();
    let mut deep = dir.path().to_path_buf();
    while deep.as_os_str().len() < 290 {
        deep = deep.join("Long nested folder");
    }
    std::fs::create_dir_all(&deep).unwrap();
    let input = deep.join(format!("{}.png", "a".repeat(170)));
    image::DynamicImage::new_rgb8(9, 7).save(&input).unwrap();
    assert_eq!(inspect(&input).unwrap().format, Format::Png);
    let output = deep.join("output");
    std::fs::create_dir_all(&output).unwrap();
    let result = convert(
        &Request {
            inputs: vec![input.clone()],
            to: Format::Webp,
            options: Options::default(),
            output_dir: output.clone(),
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(result.output.is_file());
    assert_eq!(inspect(&result.output).unwrap().format, Format::Webp);
    let csv = deep.join("table.csv");
    std::fs::write(&csv, b"Name,Count\nExample,3\n").unwrap();
    for (inputs, to) in [(vec![csv], Format::Json), (vec![deep.clone()], Format::Zip)] {
        // Archive input must not contain its output directory.
        let destination = if to == Format::Zip {
            deep.parent().unwrap().join("archives")
        } else {
            output.clone()
        };
        let converted = convert(
            &Request {
                inputs,
                to,
                options: Options::default(),
                output_dir: destination,
                conflict: Conflict::Rename,
            },
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(converted.output.is_file());
    }
}
