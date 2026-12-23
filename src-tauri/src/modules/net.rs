//! HTTP GET bersama (cuaca, wallpaper Bing) lewat ureq + native-tls (SChannel Windows).
//! `Windows.Web.Http.HttpClient` ditolak dengan galat TLS 0x80072F8F oleh
//! api.open-meteo.com di beberapa mesin, sementara SChannel lewat native-tls berhasil.

use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

pub fn get_string(url: &str) -> Result<String, String> {
    agent()
        .get(url)
        .header("User-Agent", "IkhovaNotch")
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())
}

pub fn get_bytes(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    agent()
        .get(url)
        .header("User-Agent", "IkhovaNotch")
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| e.to_string())
}

/// Unduh ke file sambil melaporkan kemajuan (byte selesai, total bila diketahui).
/// Ditulis ke `.part` dulu lalu diganti nama, agar unduhan yang terputus tidak dianggap selesai.
pub fn download(
    url: &str,
    path: &std::path::Path,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    use std::io::{Read, Write};
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(None)
        .timeout_connect(Some(Duration::from_secs(20)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let mut res = agent
        .get(url)
        .header("User-Agent", "IkhovaNotch")
        .call()
        .map_err(|e| e.to_string())?;
    let total = res.body().content_length();
    let part = path.with_extension("part");
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut reader = res.body_mut().with_config().limit(2_000_000_000).reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress(done, total);
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    if total.is_some_and(|t| t != done) {
        let _ = std::fs::remove_file(&part);
        return Err("Unduhan terputus".into());
    }
    std::fs::rename(&part, path).map_err(|e| e.to_string())
}

/// POST multipart/form-data (dipakai untuk mengirim potongan suara ke whisper-server lokal).
pub fn post_multipart(
    url: &str,
    fields: &[(&str, &str)],
    file_field: &str,
    file_name: &str,
    data: &[u8],
) -> Result<String, String> {
    let boundary = "----IkhovaBoundary7d3a9f";
    let mut body = Vec::with_capacity(data.len() + 512);
    for (k, v) in fields {
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{file_field}\"; filename=\"{file_name}\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes(),
    );
    body.extend_from_slice(data);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into();
    agent
        .post(url)
        .header(
            "Content-Type",
            &format!("multipart/form-data; boundary={boundary}"),
        )
        .send(&body[..])
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())
}
