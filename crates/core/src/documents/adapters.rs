use crate::{Error, Format, Result};
use std::{ffi::OsString, fs, path::Path};
pub fn libreoffice_args(
    input: &Path,
    from: Format,
    to: Format,
    out: &Path,
    profile: &Path,
) -> Result<Vec<OsString>> {
    let filter = match to {
        Format::Pdf => {
            if from == Format::Pptx {
                "pdf:impress_pdf_Export"
            } else if from == Format::Html {
                "pdf:writer_web_pdf_Export"
            } else if from == Format::Xlsx {
                "pdf:calc_pdf_Export"
            } else {
                "pdf:writer_pdf_Export"
            }
        }
        Format::Docx => "docx:Office Open XML Text",
        Format::Odt => "odt:writer8",
        _ => return Err(Error::Unsupported("LibreOffice target".into())),
    };
    let profile = url::Url::from_directory_path(crate::media::local_path(profile)?)
        .map_err(|_| Error::Usage("LibreOffice profile URI".into()))?;
    let mut args = vec![
        format!("-env:UserInstallation={profile}").into(),
        "--headless".into(),
        "--nologo".into(),
        "--nodefault".into(),
        "--nofirststartwizard".into(),
        "--nolockcheck".into(),
    ];
    if from == Format::Pdf {
        args.push("--infilter=writer_pdf_import".into());
    }
    args.extend([
        "--convert-to".into(),
        filter.into(),
        "--outdir".into(),
        crate::media::local_path(out)?.into_os_string(),
        crate::media::local_path(input)?.into_os_string(),
    ]);
    Ok(args)
}
pub fn pandoc_args(input: &Path, from: Format, to: Format, output: &Path) -> Result<Vec<OsString>> {
    let reader = match from {
        Format::Markdown => "markdown",
        Format::Html => "html",
        Format::Docx => "docx",
        _ => return Err(Error::Unsupported("Pandoc reader".into())),
    };
    let writer = match to {
        Format::Markdown => "markdown",
        Format::Html => "html5",
        Format::Docx => "docx",
        Format::Txt => "plain",
        _ => {
            return Err(Error::Unsupported(
                "Pandoc writer/PDF engine unavailable".into(),
            ));
        }
    };
    Ok(vec![
        "--sandbox".into(),
        "--standalone".into(),
        "--from".into(),
        reader.into(),
        "--to".into(),
        writer.into(),
        "--output".into(),
        crate::media::local_path(output.parent().unwrap_or(Path::new(".")))?
            .join(
                output
                    .file_name()
                    .ok_or_else(|| Error::Usage("Output name".into()))?,
            )
            .into_os_string(),
        "--".into(),
        crate::media::local_path(input)?.into_os_string(),
    ])
}
pub fn profile(path: &Path) -> Result<()> {
    fs::create_dir_all(path.join("user"))?;
    fs::write(
        path.join("user/registrymodifications.xcu"),
        r#"<?xml version="1.0" encoding="UTF-8"?><oor:items xmlns:oor="http://openoffice.org/2001/registry"><item oor:path="/org.openoffice.Office.Common/Security/Scripting"><prop oor:name="MacroSecurityLevel" oor:op="fuse"><value>3</value></prop><prop oor:name="DisableMacrosExecution" oor:op="fuse"><value>true</value></prop></item><item oor:path="/org.openoffice.Office.Common/Load"><prop oor:name="Update" oor:op="fuse"><value>0</value></prop></item><item oor:path="/org.openoffice.Office.Common/Security/Scripting"><prop oor:name="BlockUntrustedRefererLinks" oor:op="fuse"><value>true</value></prop><prop oor:name="DisableActiveContent" oor:op="fuse"><value>true</value></prop><prop oor:name="DisableOLEAutomation" oor:op="fuse"><value>true</value></prop></item><item oor:path="/org.openoffice.Office.Writer/Content/Update"><prop oor:name="Link" oor:op="fuse"><value>2</value></prop><prop oor:name="Field" oor:op="fuse"><value>false</value></prop><prop oor:name="Chart" oor:op="fuse"><value>false</value></prop></item><item oor:path="/org.openoffice.Office.Calc/Content/Update"><prop oor:name="Link" oor:op="fuse"><value>1</value></prop></item></oor:items>"#,
    )?;
    Ok(())
}
