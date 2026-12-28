//! Penyimpanan berkas Maklumat Pelayaran di Garage (S3-compatible).
//! Produksi memakai `garage_from_env`; tes memakai `object_store::memory::InMemory`.

use object_store::{ObjectStore, ObjectStoreExt, aws::AmazonS3Builder, path::Path};
use uuid::Uuid;

const ALLOWED_EXT: &[&str] = &["pdf", "jpg", "jpeg", "png", "webp"];

/// Klien Garage dari env GARAGE_*. Gagal kalau ada variabel yang kosong.
pub fn garage_from_env() -> object_store::Result<impl ObjectStore> {
    let var = |k: &str| match std::env::var(k) {
        Ok(v) if !v.is_empty() => Ok(v),
        _ => Err(object_store::Error::Generic {
            store: "Garage",
            source: format!("{k} wajib diisi").into(),
        }),
    };
    AmazonS3Builder::new()
        .with_endpoint(var("GARAGE_ENDPOINT")?)
        .with_region(var("GARAGE_REGION")?)
        .with_bucket_name(var("GARAGE_BUCKET")?)
        .with_access_key_id(var("GARAGE_ACCESS_KEY_ID")?)
        .with_secret_access_key(var("GARAGE_SECRET_ACCESS_KEY")?)
        .with_allow_http(true) // Garage hanya di jaringan internal compose
        .with_virtual_hosted_style_request(false)
        .build()
}

/// Simpan berkas di `notices/<operator_id>/<id>.<ext>` dan kembalikan key-nya
/// untuk dicatat pemanggil di `sailing_notices.file_path` (tabelnya menyusul di #28).
pub async fn put_notice(
    store: &(impl ObjectStore + ?Sized),
    operator_id: Uuid,
    id: Uuid,
    ext: &str,
    bytes: Vec<u8>,
) -> object_store::Result<String> {
    let ext = ext.to_ascii_lowercase();
    if !ALLOWED_EXT.contains(&ext.as_str()) {
        return Err(object_store::Error::NotSupported {
            source: format!("ekstensi berkas tidak didukung: {ext}").into(),
        });
    }
    let key = format!("notices/{operator_id}/{id}.{ext}");
    store.put(&Path::from(key.as_str()), bytes.into()).await?;
    Ok(key)
}
