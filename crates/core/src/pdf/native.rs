use super::{Action, PdfRequest};
use crate::{Conversion, Error, Result, staging};
use lopdf::{Document, Object, ObjectId, dictionary};
use std::collections::BTreeMap;
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
fn input(message: impl ToString) -> Error {
    Error::Input(message.to_string())
}
pub fn load(path: &Path) -> Result<Document> {
    if fs::metadata(path)?.len() > 512 * 1024 * 1024 {
        return Err(Error::Limit("PDF input limit is 512 MiB".into()));
    }
    let d = Document::load(path).map_err(input)?;
    if d.is_encrypted() {
        return Err(Error::Unsupported(
            "Password-protected PDFs are unsupported".into(),
        ));
    }
    if d.objects.len() > 1_000_000 || d.get_pages().len() > 10000 {
        return Err(Error::Limit("PDF object/page limit".into()));
    }
    Ok(d)
}
fn inherited(doc: &Document, id: ObjectId, key: &[u8]) -> Result<Option<Object>> {
    let mut id = id;
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..64 {
        if !seen.insert(id) {
            return Err(input("PDF page tree cycle"));
        }
        let d = doc.get_dictionary(id).map_err(input)?;
        if let Ok(v) = d.get(key) {
            return Ok(Some(v.clone()));
        }
        let Ok(parent) = d.get(b"Parent").and_then(Object::as_reference) else {
            return Ok(None);
        };
        id = parent;
    }
    Err(Error::Limit("PDF page tree depth".into()))
}
fn selected(count: usize, pages: &[u32]) -> Result<Vec<u32>> {
    if pages.is_empty() {
        return Ok((1..=count as u32).collect());
    }
    if pages.len() > 10000 || pages.iter().any(|p| *p == 0 || *p as usize > count) {
        return Err(Error::Usage("Page selection is outside the PDF".into()));
    }
    Ok(pages.to_vec())
}
fn compose(
    docs: &[Document],
    pages: &[u32],
    rotation: Option<i32>,
    cancel: &AtomicBool,
) -> Result<(Document, usize)> {
    let mut output = Document::with_version("1.7");
    let root = output.new_object_id();
    let mut kids = Vec::new();
    for doc in docs {
        let all = doc.get_pages();
        let order = selected(all.len(), if rotation.is_some() { &[] } else { pages })?;
        let rotate = selected(all.len(), pages)?;
        let ids = order
            .iter()
            .map(|_| output.new_object_id())
            .collect::<Vec<_>>();
        let mut mapped = order
            .iter()
            .zip(&ids)
            .map(|(n, id)| (all[n], *id))
            .collect::<BTreeMap<_, _>>();
        for (number, id) in order.into_iter().zip(ids) {
            if cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            let original = all[&number];
            let mut page = doc.get_dictionary(original).map_err(input)?.clone();
            for key in [b"Resources".as_slice(), b"MediaBox", b"CropBox", b"Rotate"] {
                if !page.has(key)
                    && let Some(v) = inherited(doc, original, key)?
                {
                    page.set(key, v);
                }
            }
            page.remove(b"Parent");
            if let Some(degrees) = rotation
                && rotate.contains(&number)
            {
                let old = page.get(b"Rotate").and_then(Object::as_i64).unwrap_or(0);
                page.set("Rotate", (old + i64::from(degrees)).rem_euclid(360));
            }
            let copied = copy_value(Object::Dictionary(page), doc, &mut output, &mut mapped, 0)?
                .ok_or_else(|| input("PDF page ID"))?;
            let mut page = copied.as_dict().map_err(input)?.clone();
            page.set("Parent", root);
            output.objects.insert(id, Object::Dictionary(page));
            kids.push(Object::Reference(id));
        }
    }
    let count = kids.len();
    if count == 0 || count > 10000 {
        return Err(Error::Limit("PDF output must contain 1–10000 pages".into()));
    }
    output.objects.insert(
        root,
        dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>count as i64}.into(),
    );
    let catalog = output.add_object(dictionary! {"Type"=>"Catalog","Pages"=>root});
    output.trailer.set("Root", catalog);
    output.prune_objects();
    output.compress();
    Ok((output, count))
}
// Copy only the selected pages' reachable graph. Never import an old page tree,
// catalog, form/widget ancestry or document-level structure into the new graph.
fn copy_value(
    value: Object,
    src: &Document,
    out: &mut Document,
    ids: &mut BTreeMap<ObjectId, ObjectId>,
    depth: usize,
) -> Result<Option<Object>> {
    if depth > 128 {
        return Err(Error::Limit("PDF object/page limit".into()));
    }
    Ok(match value {
        Object::Reference(id) => {
            if let Some(new) = ids.get(&id) {
                return Ok(Some(Object::Reference(*new)));
            }
            let object = src.get_object(id).map_err(input)?;
            if object.as_dict().is_ok_and(|d| {
                d.get(b"Type").and_then(Object::as_name).is_ok_and(|n| {
                    matches!(
                        n,
                        b"Page" | b"Pages" | b"Catalog" | b"Outlines" | b"StructTreeRoot"
                    )
                }) || d
                    .get(b"Subtype")
                    .and_then(Object::as_name)
                    .is_ok_and(|n| n == b"Widget")
            }) {
                return Ok(None);
            }
            let new = out.new_object_id();
            ids.insert(id, new);
            if let Some(copied) = copy_value(object.clone(), src, out, ids, depth + 1)? {
                out.objects.insert(new, copied);
                Some(Object::Reference(new))
            } else {
                ids.remove(&id);
                None
            }
        }
        Object::Array(values) => {
            let mut copied = Vec::new();
            for value in values {
                if let Some(value) = copy_value(value, src, out, ids, depth + 1)? {
                    copied.push(value);
                }
            }
            // An explicit destination without its page reference is invalid.
            if copied.first().is_some_and(|v| {
                v.as_name().is_ok_and(|n| {
                    matches!(
                        n,
                        b"Fit"
                            | b"FitH"
                            | b"FitV"
                            | b"FitR"
                            | b"FitB"
                            | b"FitBH"
                            | b"FitBV"
                            | b"XYZ"
                    )
                })
            }) {
                None
            } else {
                Some(Object::Array(copied))
            }
        }
        Object::Dictionary(dict) => {
            let mut copied = lopdf::Dictionary::new();
            for (key, value) in dict {
                if matches!(
                    key.as_slice(),
                    b"Parent"
                        | b"StructParent"
                        | b"StructParents"
                        | b"AcroForm"
                        | b"StructTreeRoot"
                        | b"Outlines"
                ) {
                    continue;
                }
                if let Some(value) = copy_value(value, src, out, ids, depth + 1)? {
                    copied.set(key, value);
                }
            }
            if copied
                .get(b"S")
                .and_then(Object::as_name)
                .is_ok_and(|n| n == b"GoTo")
                && !copied.has(b"D")
            {
                None
            } else {
                Some(copied.into())
            }
        }
        Object::Stream(mut stream) => {
            stream.dict = copy_value(Object::Dictionary(stream.dict), src, out, ids, depth + 1)?
                .ok_or_else(|| input("PDF page ID"))?
                .as_dict()
                .map_err(input)?
                .clone();
            Some(Object::Stream(stream))
        }
        other => Some(other),
    })
}
fn load_inputs(paths: &[std::path::PathBuf]) -> Result<Vec<Document>> {
    let mut total = 0;
    paths
        .iter()
        .map(|p| {
            total += fs::metadata(p)?.len();
            if total > 512 * 1024 * 1024 {
                return Err(Error::Limit("PDF job total exceeds 512 MiB".into()));
            }
            load(p)
        })
        .collect()
}
fn save(
    mut doc: Document,
    count: usize,
    output: &Path,
    request: &PdfRequest,
    cancel: &AtomicBool,
) -> Result<std::path::PathBuf> {
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let stage = staging::FileStage::new(parent)?;
    doc.save(stage.path()).map_err(input)?;
    let reopened = load(stage.path())?;
    if reopened.get_pages().len() != count {
        return Err(Error::Verification("PDF page count".into()));
    }
    for id in reopened.get_pages().values() {
        reopened.get_page_content(*id).map_err(input)?;
    }
    stage
        .publish(output, request.conflict, &request.inputs, cancel)
        .map(|v| v.0)
}
pub fn run(request: &PdfRequest, cancel: &AtomicBool) -> Result<Vec<std::path::PathBuf>> {
    run_progress(request, cancel, &|_| {})
}
pub fn run_progress(
    request: &PdfRequest,
    cancel: &AtomicBool,
    progress: &(dyn Fn(u8) + Sync),
) -> Result<Vec<std::path::PathBuf>> {
    if request.inputs.is_empty() || request.inputs.len() > 1000 {
        return Err(Error::Usage("PDF requires 1–1000 inputs".into()));
    }
    if request.action != Action::Merge && request.inputs.len() != 1 {
        return Err(Error::Usage("This PDF tool requires one input".into()));
    }
    if request.action == Action::Rotate && request.degrees % 90 != 0 {
        return Err(Error::Usage("PDF angle must be a multiple of 90".into()));
    }
    let docs = load_inputs(&request.inputs)?;
    if request.action == Action::Split {
        let src = &docs[0];
        let pages = selected(src.get_pages().len(), &request.pages)?;
        let parent = request
            .output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let stage = tempfile::Builder::new()
            .prefix(".convertine-pdf-")
            .tempdir_in(parent)?;
        for (index, page) in pages.iter().enumerate() {
            let (doc, count) = compose(&docs, &[*page], None, cancel)?;
            save(
                doc,
                count,
                &stage.path().join(format!("page-{:04}.pdf", index + 1)),
                request,
                cancel,
            )?;
            progress(((index + 1) * 100 / pages.len()) as u8);
        }
        let (dir, _) = staging::publish_directory(
            stage,
            &request.output,
            request.conflict,
            &request.inputs,
            cancel,
        )?;
        return Ok(pages
            .iter()
            .enumerate()
            .map(|(index, _)| dir.join(format!("page-{:04}.pdf", index + 1)))
            .collect());
    }
    let (doc, count) = compose(
        &docs,
        &request.pages,
        if request.action == Action::Rotate {
            Some(request.degrees)
        } else {
            None
        },
        cancel,
    )?;
    Ok(vec![save(doc, count, &request.output, request, cancel)?])
}
pub fn convert_native_request(req: &crate::Request, cancel: &AtomicBool) -> Result<Conversion> {
    convert_native_progress(req, cancel, &|_| {})
}
pub fn convert_native_progress(
    req: &crate::Request,
    cancel: &AtomicBool,
    progress: &(dyn Fn(u8) + Sync),
) -> Result<Conversion> {
    let action = req.options.pdf.action.unwrap_or(Action::Merge);
    let suffix = match action {
        Action::Merge => "merged.pdf",
        Action::Select => "selected.pdf",
        Action::Rotate => "rotated.pdf",
        Action::Split => "split",
    };
    let input = req
        .inputs
        .first()
        .ok_or_else(|| Error::Usage("PDF input".into()))?;
    let filename = if let Some(stem) = &req.options.output_stem {
        let stem = staging::sanitize_output_stem(stem)?;
        if action == Action::Split {
            stem.into()
        } else {
            format!("{stem}.pdf").into()
        }
    } else {
        staging::output_name(input, suffix)?
    };
    let output = req.output_dir.join(filename);
    if req.conflict == crate::Conflict::Skip
        && staging::destination(&output, req.conflict, &req.inputs)?.1
    {
        return Ok(Conversion {
            output,
            input_bytes: req
                .inputs
                .iter()
                .map(|p| fs::metadata(p).map(|m| m.len()))
                .collect::<std::io::Result<Vec<_>>>()?
                .iter()
                .sum(),
            output_bytes: 0,
            skipped: true,
            lossless: false,
            message: "Existing output skipped".into(),
        });
    }
    let paths = run_progress(
        &PdfRequest {
            inputs: req.inputs.clone(),
            output,
            action,
            pages: req.options.pdf.pages.clone(),
            degrees: req.options.pdf.degrees,
            conflict: req.conflict,
        },
        cancel,
        progress,
    )?;
    let output = if action == Action::Split {
        paths
            .first()
            .and_then(|p| p.parent())
            .ok_or_else(input_error)?
            .to_path_buf()
    } else {
        paths.first().ok_or_else(input_error)?.clone()
    };
    let input_bytes = req
        .inputs
        .iter()
        .map(fs::metadata)
        .collect::<std::io::Result<Vec<_>>>()?
        .iter()
        .map(|m| m.len())
        .sum();
    let output_bytes = paths
        .iter()
        .map(fs::metadata)
        .collect::<std::io::Result<Vec<_>>>()?
        .iter()
        .map(|m| m.len())
        .sum();
    Ok(Conversion{output,input_bytes,output_bytes,lossless:true,skipped:false,message:"PDF reopened; page count/content verified. Document-level bookmarks and digital signatures are not preserved.".into()})
}
fn input_error() -> Error {
    Error::Verification("No PDF output".into())
}
