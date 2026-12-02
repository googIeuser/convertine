mod support;
use convertine_core::*;
use std::{fs, path::Path, sync::atomic::AtomicBool};
fn run(path: &Path, to: Format, options: data::DataOptions) -> Result<Conversion> {
    convert(
        &Request {
            inputs: vec![path.into()],
            to,
            output_dir: path.parent().unwrap().join("out"),
            options: Options {
                data: options,
                ..Default::default()
            },
            conflict: Conflict::Rename,
        },
        &AtomicBool::new(false),
    )
}
#[test]
fn csv_json_tsv_xlsx_round_trips_strings_unicode() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("çalışma.csv");
    let text = "name,value\r\nĞüş 文件,001\r\n\"multi\nline\",\"a,b\"\r\n";
    fs::write(&input, text).unwrap();
    let json = run(&input, Format::Json, Default::default()).unwrap();
    let values: serde_json::Value =
        serde_json::from_slice(&fs::read(&json.output).unwrap()).unwrap();
    assert_eq!(values[0]["value"], "001");
    let csv = run(&json.output, Format::Csv, Default::default()).unwrap();
    let tsv = run(&csv.output, Format::Tsv, Default::default()).unwrap();
    let csv2 = run(&tsv.output, Format::Csv, Default::default()).unwrap();
    assert_eq!(
        fs::read(csv.output).unwrap(),
        fs::read(csv2.output).unwrap()
    );
    let xlsx = run(&input, Format::Xlsx, Default::default()).unwrap();
    assert_eq!(inspect(&xlsx.output).unwrap().format, Format::Xlsx);
    let back = run(&xlsx.output, Format::Csv, Default::default()).unwrap();
    let back_json = run(&back.output, Format::Json, Default::default()).unwrap();
    assert_eq!(
        values,
        serde_json::from_slice::<serde_json::Value>(&fs::read(back_json.output).unwrap()).unwrap()
    );
}
#[test]
fn toml_verifies_decimal_values_independently_of_their_spelling() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("numbers.json");
    fs::write(&input, r#"{"nested":[{"a":1.50,"b":1e5,"c":-12.300e-2}]}"#).unwrap();
    let result = run(&input, Format::Toml, Default::default()).unwrap();
    assert!(!result.lossless);
    assert!(result.message.contains("Decimal numbers were rewritten"));
    let table: toml::Value = toml::from_str(&fs::read_to_string(result.output).unwrap()).unwrap();
    let row = &table["nested"][0];
    assert_eq!(row["a"].as_float(), Some(1.5));
    assert_eq!(row["b"].as_float(), Some(100000.0));
    assert_eq!(row["c"].as_float(), Some(-0.123));

    for inexact in ["9007199254740993.0", "1.00000000000000001", "1e-500"] {
        fs::write(&input, format!(r#"{{"a":{inexact}}}"#)).unwrap();
        assert!(matches!(
            run(&input, Format::Toml, Default::default()),
            Err(Error::Verification(_))
        ));
    }
}
#[test]
fn nested_json_strategies_and_structural_losses() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("nested.json");
    fs::write(&p, r#"[{"name":"a","nested":{"n":2},"list":[1,2]}]"#).unwrap();
    assert!(run(&p, Format::Csv, Default::default()).is_err());
    let flat = run(
        &p,
        Format::Csv,
        data::DataOptions {
            nested: data::NestedStrategy::Flatten,
            ..Default::default()
        },
    )
    .unwrap();
    let text = fs::read_to_string(flat.output).unwrap();
    assert!(text.contains("nested.n"));
    assert!(!flat.lossless);
    let cells = run(
        &p,
        Format::Csv,
        data::DataOptions {
            nested: data::NestedStrategy::JsonCells,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(fs::read_to_string(cells.output).unwrap().contains("nested"));
    fs::write(&p, r#"{"null":null}"#).unwrap();
    assert!(matches!(
        run(&p, Format::Toml, Default::default()),
        Err(Error::Unsupported(_))
    ));
    fs::write(&p, r#"[{"a.b":1,"a":{"b":2}}]"#).unwrap();
    assert!(
        run(
            &p,
            Format::Csv,
            data::DataOptions {
                nested: data::NestedStrategy::Flatten,
                ..Default::default()
            }
        )
        .is_err()
    );
}
#[test]
fn yaml_toml_xml_round_trip_and_entity_rejection() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("data.json");
    let value = serde_json::json!({"name":"Türkçe 文件","n":42,"items":[true,false]});
    fs::write(&p, value.to_string()).unwrap();
    for format in [Format::Yaml, Format::Toml] {
        let a = run(&p, format, Default::default()).unwrap();
        let b = run(&a.output, Format::Json, Default::default()).unwrap();
        assert_eq!(
            value,
            serde_json::from_slice::<serde_json::Value>(&fs::read(b.output).unwrap()).unwrap()
        );
    }
    let xml = d.path().join("data.xml");
    fs::write(&xml, r#"<root id="7"><item>a</item><item>ç</item></root>"#).unwrap();
    let json = run(&xml, Format::Json, Default::default()).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&fs::read(json.output).unwrap()).unwrap();
    assert_eq!(v["root"]["@id"], "7");
    assert_eq!(v["root"]["item"][1]["#text"], "ç");
    assert!(!json.lossless);
    fs::write(
        &xml,
        r#"<!DOCTYPE x [<!ENTITY secret SYSTEM "file:///C:/Windows/win.ini">]><x>&secret;</x>"#,
    )
    .unwrap();
    assert!(run(&xml, Format::Json, Default::default()).is_err());
}
#[test]
fn xlsx_sparse_rows_and_empty_cells_are_preserved() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("empty.csv");
    fs::write(&input, "a,b,c\n1,,\n,,\n2,3,4\n").unwrap();
    let xlsx = run(&input, Format::Xlsx, Default::default()).unwrap();
    let back = run(&xlsx.output, Format::Csv, Default::default()).unwrap();
    let expected = run(&input, Format::Json, Default::default()).unwrap();
    let actual = run(&back.output, Format::Json, Default::default()).unwrap();
    assert_eq!(
        fs::read(expected.output).unwrap(),
        fs::read(actual.output).unwrap()
    );
}
#[test]
fn text_probes_use_content_and_tolerate_a_split_utf8_header() {
    let d = tempfile::tempdir().unwrap();
    let wrong = d.path().join("wrong.txt");
    fs::write(&wrong, "name,value\nç,1\n").unwrap();
    let info = inspect(&wrong).unwrap();
    assert_eq!(info.format, Format::Txt);
    assert!(!info.extension_mismatch);
    let long = d.path().join("large.csv");
    let mut text = String::from("name,value\n");
    while text.len() < 70000 {
        text.push_str("ğ,文件\n");
    }
    fs::write(&long, text).unwrap();
    assert_eq!(inspect(&long).unwrap().format, Format::Csv);
    let pdf = d.path().join("pdf-wrong.txt");
    fs::write(&pdf, b"%PDF-1.7\nASCII PDF header\n").unwrap();
    assert_eq!(inspect(&pdf).unwrap().format, Format::Pdf);
}

#[test]
fn late_legacy_csv_never_publishes_replacement_characters() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("late.csv");
    let text = format!("name,value\n{}İstanbul,şeker\n", "ASCII,001\n".repeat(8000));
    let (bytes, _, errors) = encoding_rs::WINDOWS_1254.encode(&text);
    assert!(!errors);
    fs::write(&input, bytes).unwrap();
    let result = run(&input, Format::Json, Default::default()).unwrap();
    let values: serde_json::Value =
        serde_json::from_slice(&fs::read(result.output).unwrap()).unwrap();
    assert_eq!(values[8000]["name"], "İstanbul");
    assert_eq!(values[8000]["value"], "şeker");
}
#[test]
fn explicit_tsv_keeps_commas_in_cells() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("commas.tsv");
    fs::write(&input, "a,b,c\tname\r\n1,2,3\tAda\r\n").unwrap();
    let result = run(&input, Format::Json, Default::default()).unwrap();
    let values: serde_json::Value =
        serde_json::from_slice(&fs::read(result.output).unwrap()).unwrap();
    assert_eq!(values, serde_json::json!([{"a,b,c":"1,2,3","name":"Ada"}]));
}

#[test]
fn cancellation_during_csv_is_cancelled_not_input_error() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("large.csv");
    fs::write(&input, format!("a,b\n{}", "a,b\n".repeat(2_000_000))).unwrap();
    let cancel = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(20));
            cancel.store(true, std::sync::atomic::Ordering::Release);
        });
        let r = convert(
            &Request {
                inputs: vec![input],
                to: Format::Json,
                output_dir: d.path().join("out"),
                options: Options::default(),
                conflict: Conflict::Rename,
            },
            &cancel,
        );
        assert!(matches!(r, Err(Error::Cancelled)), "{r:?}");
    });
}

#[test]
fn json_column_order_follows_the_source() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("order.json");
    fs::write(&p, r#"[{"z":"1","a":"2"},{"b":"3","a":"4"}]"#).unwrap();
    let out = run(&p, Format::Csv, Default::default()).unwrap();
    assert_eq!(
        fs::read_to_string(out.output).unwrap().lines().next(),
        Some("z,a,b")
    );
}
#[test]
fn xlsx_dates_are_iso_values_not_serial_numbers() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("dates.xlsx");
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write_string(0, 0, "date").unwrap();
    sheet
        .write_datetime_with_format(
            1,
            0,
            rust_xlsxwriter::ExcelDateTime::from_ymd(2024, 2, 29).unwrap(),
            &rust_xlsxwriter::Format::new().set_num_format("yyyy-mm-dd"),
        )
        .unwrap();
    book.save(&p).unwrap();
    let out = run(&p, Format::Csv, Default::default()).unwrap();
    assert!(
        fs::read_to_string(out.output)
            .unwrap()
            .contains("2024-02-29")
    );
}

#[test]
fn verification_files_use_owned_partial_names() {
    use notify::Watcher;
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("in.csv");
    fs::write(&p, "a,b\n1,2\n").unwrap();
    let out = d.path().join("out");
    fs::create_dir(&out).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |e| {
        let _ = tx.send(e);
    })
    .unwrap();
    watcher
        .watch(&out, notify::RecursiveMode::NonRecursive)
        .unwrap();
    run(&p, Format::Xlsx, Default::default()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
    let paths = rx
        .try_iter()
        .filter_map(|e: notify::Result<notify::Event>| e.ok())
        .flat_map(|e| e.paths)
        .collect::<Vec<_>>();
    assert!(!paths.is_empty());
    assert!(
        !paths
            .iter()
            .any(|p| p.file_name().unwrap().to_string_lossy().starts_with(".tmp")),
        "{paths:?}"
    );
}

#[test]
fn csv_sniffing_does_not_reward_commas_inside_tabular_cells() {
    let d = tempfile::tempdir().unwrap();
    let input = d.path().join("table.csv");
    fs::write(&input, "a,b,c\tname\n1,2,3\tAda\n").unwrap();
    let out = run(&input, Format::Json, Default::default()).unwrap();
    let values: serde_json::Value = serde_json::from_slice(&fs::read(out.output).unwrap()).unwrap();
    assert_eq!(values, serde_json::json!([{"a,b,c":"1,2,3","name":"Ada"}]));
}

#[test]
fn explicit_utf8_bom_with_malformed_tail_fails_without_publication() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("bom.csv");
    let mut bytes = b"\xef\xbb\xbfname,value\n".to_vec();
    bytes.extend_from_slice(b"a,\x80\n");
    fs::write(&p, bytes).unwrap();
    assert!(run(&p, Format::Json, Default::default()).is_err());
    assert!(!d.path().join("out/bom.json").exists());
}
