/*
 * src/handlers/upload.rs
 * 职责: 文件上传 (P7: 迁移至 AppError)
 */
use axum::{
    extract::{Multipart, multipart::Field},
    Json,
    body::Bytes,
};
use std::path::Path;
use tokio::fs;
use uuid::Uuid;

use super::{AppError, AppResult, AppState};

#[derive(serde::Serialize)]
pub struct UploadResponse {
    pub url: String,
}

pub async fn upload_file_handler(
    mut multipart: Multipart,
) -> AppResult<Json<UploadResponse>> {
    loop {
        let field: Field = match multipart.next_field().await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(e) => return Err(AppError::BadRequest(format!("multipart error: {}", e))),
        };

        let name = field.name().unwrap_or("").to_string();

        if name == "file" {
            let file_name = field.file_name().unwrap_or("unknown.jpg").to_string();

            let data: Bytes = field.bytes().await
                .map_err(|e| AppError::Internal(format!("read bytes error: {}", e)))?;

            let ext = Path::new(&file_name).extension().and_then(|s| s.to_str()).unwrap_or("jpg");
            let new_filename = format!("{}.{}", Uuid::new_v4(), ext);
            let upload_dir = "uploads";

            if !Path::new(upload_dir).exists() {
                fs::create_dir_all(upload_dir).await
                    .map_err(|e| AppError::Internal(format!("create dir error: {}", e)))?;
            }

            let file_path = Path::new(upload_dir).join(&new_filename);
            fs::write(&file_path, &data).await
                .map_err(|e| AppError::Internal(format!("write file error: {}", e)))?;

            return Ok(Json(UploadResponse { url: format!("/uploads/{}", new_filename) }));
        }
    }

    Err(AppError::BadRequest("no file field in request".to_string()))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::post;
    axum::Router::new()
        .route("/api/v1/upload", post(upload_file_handler))
}
