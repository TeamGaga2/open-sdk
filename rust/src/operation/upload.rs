//! Images: uploading an image, and building an attachment from an image URL.

use super::{invalid, required};
use crate::client::{require_data, ApiRequest};
use crate::error::{service_error, ImageError, SdkError};
use crate::imaging::{self, MAX_IMAGE_BYTES};
use crate::model::{Attachment, UploadedImage};
use crate::Client;

impl Client {
    /// Upload an image. `POST /bot/v1/upload/images`
    ///
    /// Only JPEG, PNG, and WebP are accepted, up to 5 MB. The platform reviews every image
    /// and rejects the ones that break its content rules. Each bot may upload a limited
    /// number of images per day (10 by default); see [`UploadImageError::DailyLimitExceeded`].
    ///
    /// The result holds only the URL. To post the image, turn it into an attachment with
    /// [`Attachment::from_image_bytes`].
    pub fn upload_image(&self) -> UploadImage {
        UploadImage {
            client: self.clone(),
            image: None,
            filename: None,
        }
    }

    /// Download an image and build an attachment for it.
    ///
    /// The size, MIME type, dimensions, and blur hash are computed from the downloaded
    /// bytes. Only `http` and `https` URLs are accepted, the image must be JPEG, PNG, or
    /// WebP, and the download stops with [`ImageError::TooLarge`] past 5 MB. The Bot Token
    /// is not sent to the host.
    ///
    /// The SDK requests whatever URL you pass. Do not pass a URL supplied by an untrusted
    /// user without checking where it points.
    ///
    /// If you already hold the bytes, use [`Attachment::from_image_bytes`] instead and skip
    /// the download.
    pub async fn attachment_from_url(
        &self,
        url: impl Into<String>,
    ) -> Result<Attachment, ImageError> {
        let url = url.into();
        let bytes = self.download_image(&url).await?;
        // Decoding is CPU-bound; keep it off the async worker threads.
        tokio::task::spawn_blocking(move || Attachment::from_image_bytes(url, &bytes))
            .await
            .map_err(|err| ImageError::Decode(Box::new(err)))?
    }
}

/// Request builder for [`Client::upload_image`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct UploadImage {
    client: Client,
    image: Option<Vec<u8>>,
    filename: Option<String>,
}

service_error! {
    /// Errors for [`Client::upload_image`].
    UploadImageError {
        /// The server did not accept the file: it is not a JPEG, PNG, or WebP image, or it is larger than 5 MB.
        InvalidImage = 1003 => "the server did not accept the file as an image",
        /// The image did not pass content review and was not stored.
        ImageRejected = 1011 => "the image did not pass content review",
        /// The bot has used up its image uploads for today. Try again tomorrow.
        DailyLimitExceeded = 1012 => "the daily image upload limit is used up",
    }
}

impl UploadImage {
    /// The image bytes. Required. JPEG, PNG, or WebP, up to 5 MB.
    pub fn image(mut self, bytes: impl Into<Vec<u8>>) -> Self {
        self.image = Some(bytes.into());
        self
    }

    /// File name sent with the upload. Defaults to `image.<ext>`.
    /// The server names the stored file itself, so this does not affect the URL.
    pub fn filename(mut self, filename: impl Into<String>) -> Self {
        self.filename = Some(filename.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<UploadedImage, SdkError<UploadImageError>> {
        let image = required(self.image, "image")?;
        if image.len() > MAX_IMAGE_BYTES {
            return Err(invalid("image", "must be at most 5 MB").into());
        }
        let format = imaging::sniff(&image)
            .ok_or_else(|| invalid("image", "must be a JPEG, PNG, or WebP image"))?;
        let filename = self
            .filename
            .unwrap_or_else(|| format!("image.{}", format.extension()));
        let data = self
            .client
            .call(ApiRequest::post("/v1/upload/images").file(
                filename,
                format.content_type(),
                image,
            ))
            .await?;
        require_data(data)
    }
}
