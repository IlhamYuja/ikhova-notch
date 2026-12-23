//! Alat PDF (jendela tersendiri, baru dimuat saat dibuka):
//! - buka/simpan PDF, gambar tanda tangan, gambar, dan QR (penyuntingan di frontend
//!   dengan pdf-lib; Rust hanya menyediakan dialog file dan menulis hasilnya);
//! - konversi Word → PDF dan PDF → Word memakai Microsoft Word yang terpasang
//!   (hasil paling rapi), atau LibreOffice bila Word tidak ada.

use std::path::{Path, PathBuf};

use base64::Engine;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, FileSaveDialog, IFileOpenDialog, IFileSaveDialog, FOS_FILEMUSTEXIST,
    FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, SIGDN_FILESYSPATH,
};
use windows_core::{HSTRING, PCWSTR, PWSTR};

pub const LABEL: &str = "pdf";

/// Harus `async`: di Windows, membuat jendela dari perintah sinkron (thread utama)
/// membuat WebView2 macet — jendela kosong putih dan tidak bisa ditutup.
#[tauri::command]
pub async fn pdf_window_open(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        let _ = w.set_focus();
        return Ok(());
    }
    WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html?pdf".into()))
        .title("Alat PDF · Ikhova Notch")
        .inner_size(1040.0, 760.0)
        .min_inner_size(760.0, 520.0)
        .center()
        .focused(true)
        .additional_browser_args(super::picker::BROWSER_ARGS)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn take(p: PWSTR) -> String {
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

fn filters(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "word" => ("Dokumen Word", "*.docx;*.doc;*.rtf;*.odt"),
        "image" => ("Gambar", "*.png;*.jpg;*.jpeg"),
        _ => ("PDF", "*.pdf"),
    }
}

fn open_dialog(kind: &str) -> Result<Option<String>, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| e.message())?;
        let opts = dialog.GetOptions().map_err(|e| e.message())?;
        dialog
            .SetOptions(opts | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)
            .map_err(|e| e.message())?;
        let (label, spec) = filters(kind);
        let (label, spec) = (HSTRING::from(label), HSTRING::from(spec));
        let _ = dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
            pszName: PCWSTR(label.as_ptr()),
            pszSpec: PCWSTR(spec.as_ptr()),
        }]);
        if dialog.Show(None).is_err() {
            return Ok(None);
        }
        let item = dialog.GetResult().map_err(|e| e.message())?;
        Ok(Some(take(
            item.GetDisplayName(SIGDN_FILESYSPATH)
                .map_err(|e| e.message())?,
        )))
    }
}

fn save_dialog(suggested: &str) -> Result<Option<String>, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| e.message())?;
        let opts = dialog.GetOptions().map_err(|e| e.message())?;
        dialog
            .SetOptions(opts | FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM)
            .map_err(|e| e.message())?;
        let (label, spec) = (HSTRING::from("PDF"), HSTRING::from("*.pdf"));
        let _ = dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
            pszName: PCWSTR(label.as_ptr()),
            pszSpec: PCWSTR(spec.as_ptr()),
        }]);
        let _ = dialog.SetDefaultExtension(&HSTRING::from("pdf"));
        let _ = dialog.SetFileName(&HSTRING::from(suggested));
        if dialog.Show(None).is_err() {
            return Ok(None);
        }
        let item = dialog.GetResult().map_err(|e| e.message())?;
        Ok(Some(take(
            item.GetDisplayName(SIGDN_FILESYSPATH)
                .map_err(|e| e.message())?,
        )))
    }
}

/// Pilih file (`kind` = "pdf" | "word" | "image"). File yang dipilih diizinkan untuk
/// dibaca frontend lewat protokol `asset:`.
#[tauri::command]
pub async fn pdf_pick(app: AppHandle, kind: String) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || open_dialog(&kind))
        .await
        .map_err(|e| e.to_string())??;
    if let Some(path) = &picked {
        let _ = app.asset_protocol_scope().allow_file(path);
    }
    Ok(picked)
}

/// Izinkan membaca PDF yang diseret ke jendela Alat PDF (hanya file .pdf yang ada).
#[tauri::command]
pub fn pdf_allow(app: AppHandle, path: String) -> Result<(), String> {
    let p = Path::new(&path);
    let is_pdf = p
        .extension()
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false);
    if !is_pdf || !p.is_file() {
        return Err("Hanya file PDF".into());
    }
    app.asset_protocol_scope()
        .allow_file(p)
        .map_err(|e| e.to_string())
}

/// Simpan PDF hasil suntingan (base64) lewat dialog "Simpan sebagai".
#[tauri::command]
pub async fn pdf_save(data: String, suggested: String) -> Result<Option<String>, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = save_dialog(&suggested)? else {
            return Ok(None);
        };
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(Some(path))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Nama keluaran yang belum dipakai: "laporan.pdf", "laporan (2).pdf", …
pub fn free_name(src: &Path, ext: &str) -> PathBuf {
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "dokumen".into());
    let dir = src.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut out = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while out.exists() {
        out = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    out
}

fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
}

/// Konversi lewat Microsoft Word (COM, lewat PowerShell). Format: 17 = PDF, 16 = DOCX.
fn convert_with_word(src: &Path, out: &Path, to_pdf: bool) -> Result<(), String> {
    let format = if to_pdf { 17 } else { 16 };
    let q = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$ErrorActionPreference='Stop'; $w=New-Object -ComObject Word.Application; $w.Visible=$false; $w.DisplayAlerts=0; \
         try {{ $d=$w.Documents.Open('{src}', $false, $true); $d.SaveAs2('{out}', {format}); $d.Close($false) }} finally {{ $w.Quit() }}",
        src = q(src),
        out = q(out),
    );
    let status = hidden(std::process::Command::new("powershell").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        &script,
    ]))
    .status()
    .map_err(|e| e.to_string())?;
    if status.success() && out.exists() {
        Ok(())
    } else {
        Err("Word gagal mengonversi".into())
    }
}

fn soffice() -> Option<PathBuf> {
    [
        "C:\\Program Files\\LibreOffice\\program\\soffice.exe",
        "C:\\Program Files (x86)\\LibreOffice\\program\\soffice.exe",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|p| p.exists())
}

fn convert_with_libreoffice(src: &Path, out: &Path, to_pdf: bool) -> Result<(), String> {
    let exe = soffice().ok_or("Microsoft Word atau LibreOffice tidak ditemukan")?;
    let dir = std::env::temp_dir().join(format!("winisland-convert-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--headless");
    if !to_pdf {
        cmd.arg("--infilter=writer_pdf_import");
    }
    cmd.args([
        "--convert-to",
        if to_pdf {
            "pdf"
        } else {
            "docx:MS Word 2007 XML"
        },
        "--outdir",
    ])
    .arg(&dir)
    .arg(src);
    let status = hidden(&mut cmd).status().map_err(|e| e.to_string())?;
    let produced = dir.join(format!(
        "{}.{}",
        src.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        if to_pdf { "pdf" } else { "docx" }
    ));
    if !status.success() || !produced.exists() {
        return Err("LibreOffice gagal mengonversi".into());
    }
    std::fs::rename(&produced, out)
        .or_else(|_| std::fs::copy(&produced, out).map(|_| ()))
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// Konversi `path` ke "pdf" atau "docx"; hasilnya di folder yang sama. Mengembalikan path hasil.
#[tauri::command]
pub async fn pdf_convert(path: String, to: String) -> Result<String, String> {
    let to_pdf = match to.as_str() {
        "pdf" => true,
        "docx" => false,
        _ => return Err("Format tidak dikenal".into()),
    };
    tauri::async_runtime::spawn_blocking(move || {
        let src = PathBuf::from(&path);
        if !src.exists() {
            return Err("File tidak ditemukan".to_string());
        }
        let out = free_name(&src, if to_pdf { "pdf" } else { "docx" });
        convert_with_word(&src, &out, to_pdf)
            .or_else(|_| convert_with_libreoffice(&src, &out, to_pdf))
            .map(|_| out.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    #[test]
    fn free_name_avoids_overwrite() {
        let dir = std::env::temp_dir().join(format!("winisland-pdf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("laporan.docx");
        std::fs::write(&src, b"x").unwrap();
        assert_eq!(
            super::free_name(&src, "pdf").file_name().unwrap(),
            "laporan.pdf"
        );
        std::fs::write(dir.join("laporan.pdf"), b"x").unwrap();
        assert_eq!(
            super::free_name(&src, "pdf").file_name().unwrap(),
            "laporan (2).pdf"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
