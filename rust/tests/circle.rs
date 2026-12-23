//! Image upload, attachments built from images, circle topics, and posts.

mod common;

use std::io::Cursor;

use common::{fail, ok, setup};
use image::{ImageFormat, Rgb, RgbImage};
use serde_json::json;
use tgg_open_sdk::model::Attachment;
use tgg_open_sdk::operation::circle::{CreatePostError, ListTopicsError};
use tgg_open_sdk::operation::upload::UploadImageError;
use tgg_open_sdk::{
    BuildError, ChannelId, CommunityId, ImageError, PostId, RoleId, SdkError, TopicId, UserId,
};
use wiremock::matchers::{body_json, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, ResponseTemplate};

const CIRCLE: ChannelId = ChannelId::new(5);

/// A small gradient image in the given format.
fn picture(format: ImageFormat, width: u32, height: u32) -> Vec<u8> {
    let image = RgbImage::from_fn(width, height, |x, y| {
        Rgb([(x * 40) as u8, (y * 60) as u8, 128])
    });
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

fn png() -> Vec<u8> {
    picture(ImageFormat::Png, 6, 4)
}

fn cover() -> Attachment {
    Attachment::new("c.png", "https://cdn/c.png", 3)
        .content_type("image/png")
        .dimensions(6, 4)
        .blur_hash("L00000fQfQfQ")
}

// ---------------------------------------------------------------------------
// upload_image
// ---------------------------------------------------------------------------

#[tokio::test]
async fn upload_image_sends_a_multipart_file() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/api/bot/v1/upload/images"))
        .respond_with(ok(json!({
            "url": "https://s3/images/a.png", "path": "images/a.png",
            "cloudfront_url": "https://cdn/images/a.png", "md5": "abc"
        })))
        .mount(&server)
        .await;

    let image = png();
    let uploaded = client
        .upload_image()
        .image(image.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(uploaded.url, "https://s3/images/a.png");
    assert_eq!(uploaded.path, "images/a.png");
    assert_eq!(uploaded.md5, "abc");
    assert_eq!(uploaded.best_url(), "https://cdn/images/a.png");

    let request = &server.received_requests().await.unwrap()[0];
    let content_type = request.headers["content-type"].to_str().unwrap();
    assert!(content_type.starts_with("multipart/form-data; boundary="));
    let body = String::from_utf8_lossy(&request.body);
    assert!(
        body.contains(r#"Content-Disposition: form-data; name="file"; filename="image.png""#),
        "{body}"
    );
    assert!(body.contains("Content-Type: image/png"), "{body}");
    assert!(request
        .body
        .windows(image.len())
        .any(|window| window == image));
}

#[tokio::test]
async fn upload_image_uses_the_given_filename_and_falls_back_to_the_origin_url() {
    let (server, client) = setup().await;
    Mock::given(path("/api/bot/v1/upload/images"))
        .respond_with(ok(
            json!({ "url": "https://s3/a.jpg", "path": "a.jpg", "md5": "m" }),
        ))
        .mount(&server)
        .await;
    let uploaded = client
        .upload_image()
        .image(picture(ImageFormat::Jpeg, 4, 4))
        .filename("cat.jpg")
        .send()
        .await
        .unwrap();
    assert_eq!(uploaded.cloudfront_url, None);
    assert_eq!(uploaded.best_url(), "https://s3/a.jpg");

    let request = &server.received_requests().await.unwrap()[0];
    let body = String::from_utf8_lossy(&request.body);
    assert!(body.contains(r#"filename="cat.jpg""#), "{body}");
    assert!(body.contains("Content-Type: image/jpeg"), "{body}");
}

#[tokio::test]
async fn upload_image_validates_locally() {
    let (server, client) = setup().await;

    let err = client.upload_image().send().await.unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::MissingField("image"))
    ));

    let err = client
        .upload_image()
        .image(b"GIF89a....".to_vec())
        .send()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            SdkError::Build(BuildError::InvalidField { field: "image", .. })
        ),
        "{err:?}"
    );

    let mut huge = png();
    huge.resize(5 * 1024 * 1024 + 1, 0);
    let err = client.upload_image().image(huge).send().await.unwrap_err();
    assert!(
        matches!(
            err,
            SdkError::Build(BuildError::InvalidField { field: "image", .. })
        ),
        "{err:?}"
    );

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn upload_image_errors() {
    for (code, expected) in [
        (1003, UploadImageError::InvalidImage),
        (1011, UploadImageError::ImageRejected),
        (1012, UploadImageError::DailyLimitExceeded),
    ] {
        let (server, client) = setup().await;
        Mock::given(path("/api/bot/v1/upload/images"))
            .respond_with(fail(code))
            .mount(&server)
            .await;
        let err = client.upload_image().image(png()).send().await.unwrap_err();
        assert_eq!(err.into_service_error(), Some(expected));
    }
}

// ---------------------------------------------------------------------------
// Attachments built from images
// ---------------------------------------------------------------------------

#[test]
fn attachment_from_image_bytes_fills_in_the_metadata() {
    for (format, content_type, name) in [
        (ImageFormat::Png, "image/png", "image.png"),
        (ImageFormat::Jpeg, "image/jpeg", "image.jpg"),
        (ImageFormat::WebP, "image/webp", "image.webp"),
    ] {
        let bytes = picture(format, 40, 30);
        let attachment = Attachment::from_image_bytes("https://cdn.test", &bytes).unwrap();
        assert_eq!(attachment.filename, name);
        assert_eq!(attachment.url, "https://cdn.test");
        assert_eq!(attachment.size as usize, bytes.len());
        assert_eq!(attachment.content_type.as_deref(), Some(content_type));
        assert_eq!((attachment.width, attachment.height), (Some(40), Some(30)));
        let hash = attachment.blur_hash.unwrap();
        // 4x3 components: a size flag, a maximum, 4 characters of DC, and 11 AC pairs.
        assert_eq!(hash.len(), 28, "{hash}");
        assert!(hash.starts_with('L'), "{hash}");
    }
}

#[test]
fn attachment_from_image_bytes_takes_the_filename_from_the_url() {
    let attachment =
        Attachment::from_image_bytes("https://cdn.test/attachments/x-1.png?v=2", &png()).unwrap();
    assert_eq!(attachment.filename, "x-1.png");
}

#[test]
fn attachment_from_image_bytes_rejects_bad_input() {
    let err = Attachment::from_image_bytes("https://x/a.gif", b"GIF89a").unwrap_err();
    assert!(matches!(err, ImageError::UnsupportedFormat), "{err:?}");

    let mut truncated = png();
    truncated.truncate(20);
    let err = Attachment::from_image_bytes("https://x/a.png", &truncated).unwrap_err();
    assert!(matches!(err, ImageError::Decode(_)), "{err:?}");

    let mut huge = png();
    huge.resize(5 * 1024 * 1024 + 1, 0);
    let err = Attachment::from_image_bytes("https://x/a.png", &huge).unwrap_err();
    assert!(matches!(err, ImageError::TooLarge), "{err:?}");
}

#[test]
fn attachment_serializes_the_blur_hash_and_parses_it_back() {
    let attachment = Attachment::from_image_bytes("https://cdn.test/a.png", &png()).unwrap();
    let value = serde_json::to_value(&attachment).unwrap();
    assert_eq!(value["blur_hash"], json!(attachment.blur_hash));
    assert_eq!(value["content_type"], "image/png");
    let back: Attachment = serde_json::from_value(value).unwrap();
    assert_eq!(back, attachment);

    // Attachments without a blur hash still parse, and the field is left out when unset.
    let plain = Attachment::new("a.txt", "https://x/a.txt", 1);
    assert!(serde_json::to_value(&plain)
        .unwrap()
        .get("blur_hash")
        .is_none());
}

#[tokio::test]
async fn attachment_from_url_downloads_without_the_bot_token() {
    let (server, client) = setup().await;
    let image = picture(ImageFormat::WebP, 12, 8);
    Mock::given(method("GET"))
        .and(path("/files/pic.webp"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(image.clone()))
        .mount(&server)
        .await;

    let url = format!("{}/files/pic.webp", server.uri());
    let attachment = client.attachment_from_url(&url).await.unwrap();
    assert_eq!(attachment.url, url);
    assert_eq!(attachment.filename, "pic.webp");
    assert_eq!(attachment.size as usize, image.len());
    assert_eq!(attachment.content_type.as_deref(), Some("image/webp"));
    assert_eq!((attachment.width, attachment.height), (Some(12), Some(8)));
    assert!(attachment.blur_hash.is_some());

    let request = &server.received_requests().await.unwrap()[0];
    assert!(!request.headers.contains_key("authorization"));
}

#[tokio::test]
async fn attachment_from_url_rejects_bad_urls_and_responses() {
    let (server, client) = setup().await;
    Mock::given(path("/missing"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    Mock::given(path("/page"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>"))
        .mount(&server)
        .await;
    Mock::given(path("/huge"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![0u8; 5 * 1024 * 1024 + 1]))
        .mount(&server)
        .await;
    let at = |p: &str| format!("{}{p}", server.uri());

    for url in ["ftp://x/a.png", "file:///etc/passwd", "not a url"] {
        let err = client.attachment_from_url(url).await.unwrap_err();
        assert!(matches!(err, ImageError::InvalidUrl(_)), "{url}: {err:?}");
    }
    let err = client
        .attachment_from_url(at("/missing"))
        .await
        .unwrap_err();
    assert!(matches!(err, ImageError::Http { status: 404 }), "{err:?}");
    let err = client.attachment_from_url(at("/page")).await.unwrap_err();
    assert!(matches!(err, ImageError::UnsupportedFormat), "{err:?}");
    let err = client.attachment_from_url(at("/huge")).await.unwrap_err();
    assert!(matches!(err, ImageError::TooLarge), "{err:?}");
}

// ---------------------------------------------------------------------------
// list_topics
// ---------------------------------------------------------------------------

#[tokio::test]
async fn list_topics() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/circle/topic/5"))
        .and(query_param_is_missing("page"))
        .and(query_param_is_missing("size"))
        .and(query_param_is_missing("topic_id"))
        .respond_with(ok(json!([{
            "topic_id": "11", "name": "news", "post_number": 3, "post_pv_number": 40,
            "post_like_number": 5, "position": 1
        }])))
        .mount(&server)
        .await;
    let topics = client.list_topics().circle_id(CIRCLE).send().await.unwrap();
    assert_eq!(topics.len(), 1);
    assert_eq!(topics[0].topic_id, TopicId::new(11));
    assert_eq!(topics[0].name, "news");
    assert_eq!(topics[0].post_number, 3);
    assert_eq!(topics[0].post_pv_number, 40);
    assert_eq!(topics[0].post_like_number, 5);
    assert_eq!(topics[0].position, 1);
}

#[tokio::test]
async fn list_topics_paging_and_empty_data() {
    let (server, client) = setup().await;
    Mock::given(method("GET"))
        .and(path("/api/bot/v1/circle/topic/5"))
        .and(query_param("page", "2"))
        .and(query_param("size", "20"))
        .and(query_param("topic_id", "11"))
        .respond_with(ok(json!(null)))
        .mount(&server)
        .await;
    let topics = client
        .list_topics()
        .circle_id(CIRCLE)
        .page(2)
        .limit(20)
        .topic_id(TopicId::new(11))
        .send()
        .await
        .unwrap();
    assert!(topics.is_empty());
}

#[tokio::test]
async fn list_topics_errors() {
    let err = setup().await.1.list_topics().send().await.unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::MissingField("circle_id"))
    ));

    for (code, expected) in [
        (1002, ListTopicsError::CircleNotFound),
        (1200, ListTopicsError::PermissionDenied),
    ] {
        let (server, client) = setup().await;
        Mock::given(path("/api/bot/v1/circle/topic/5"))
            .respond_with(fail(code))
            .mount(&server)
            .await;
        let err = client
            .list_topics()
            .circle_id(CIRCLE)
            .send()
            .await
            .unwrap_err();
        assert_eq!(err.into_service_error(), Some(expected));
    }
}

// ---------------------------------------------------------------------------
// create_post
// ---------------------------------------------------------------------------

#[tokio::test]
async fn create_post_minimal() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/api/bot/v1/circle/post/5"))
        .and(body_json(json!({
            "title": "hello",
            "content": "world",
            "cover": r#"{"filename":"c.png","url":"https://cdn/c.png","size":3,"content_type":"image/png","width":6,"height":4,"blur_hash":"L00000fQfQfQ"}"#,
        })))
        .respond_with(ok(json!({
            "post_id": "77", "community_id": "9", "channel_id": "5", "topic_id": null
        })))
        .mount(&server)
        .await;
    let post = client
        .create_post()
        .circle_id(CIRCLE)
        .title("hello")
        .content("world")
        .cover(cover())
        .send()
        .await
        .unwrap();
    assert_eq!(post.post_id, PostId::new(77));
    assert_eq!(post.community_id, CommunityId::new(9));
    assert_eq!(post.channel_id, CIRCLE);
    assert_eq!(post.topic_id, None);
}

#[tokio::test]
async fn create_post_full() {
    let (server, client) = setup().await;
    Mock::given(method("POST"))
        .and(path("/api/bot/v1/circle/post/5"))
        .respond_with(ok(json!({
            "post_id": "77", "community_id": "9", "channel_id": "5", "topic_id": "11"
        })))
        .mount(&server)
        .await;
    let second = Attachment::new("b.jpg", "https://cdn/b.jpg", 9);
    let post = client
        .create_post()
        .circle_id(CIRCLE)
        .title("hello")
        .content("world")
        .cover(cover())
        .topic_id(TopicId::new(11))
        .mention(UserId::new(7))
        .mention(UserId::new(8))
        .mention_role(RoleId::new(3))
        .attachment(cover())
        .attachment(second.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(post.topic_id, Some(TopicId::new(11)));

    let request = &server.received_requests().await.unwrap()[0];
    let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body["topic_id"], "11");
    assert_eq!(body["mentions"], json!(["7", "8"]));
    assert_eq!(body["mention_roles"], json!(["3"]));
    // The cover and the attachments are JSON text, not nested JSON.
    let cover_back: Attachment = serde_json::from_str(body["cover"].as_str().unwrap()).unwrap();
    assert_eq!(cover_back, cover());
    let attachments: Vec<Attachment> =
        serde_json::from_str(body["attachments"].as_str().unwrap()).unwrap();
    assert_eq!(attachments, vec![cover(), second]);
    assert!(body.get("post_type").is_none());
    assert!(body.get("has_video").is_none());
}

#[tokio::test]
async fn create_post_validates_locally() {
    let (server, client) = setup().await;
    let base = || {
        client
            .create_post()
            .circle_id(CIRCLE)
            .title("t")
            .content("c")
    };

    let err = base().send().await.unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::MissingField("cover"))
    ));
    let err = client
        .create_post()
        .title("t")
        .content("c")
        .cover(cover())
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::MissingField("circle_id"))
    ));
    let err = client
        .create_post()
        .circle_id(CIRCLE)
        .content("c")
        .cover(cover())
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::MissingField("title"))
    ));
    let err = client
        .create_post()
        .circle_id(CIRCLE)
        .title("t")
        .cover(cover())
        .send()
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        SdkError::Build(BuildError::MissingField("content"))
    ));
    let err = base().title("   ").cover(cover()).send().await.unwrap_err();
    assert!(
        matches!(
            err,
            SdkError::Build(BuildError::InvalidField { field: "title", .. })
        ),
        "{err:?}"
    );

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn create_post_errors() {
    for (code, expected) in [
        (1002, CreatePostError::CircleNotFound),
        (1011, CreatePostError::ContentRejected),
        (1200, CreatePostError::PermissionDenied),
    ] {
        let (server, client) = setup().await;
        Mock::given(path("/api/bot/v1/circle/post/5"))
            .respond_with(fail(code))
            .mount(&server)
            .await;
        let err = client
            .create_post()
            .circle_id(CIRCLE)
            .title("t")
            .content("c")
            .cover(cover())
            .send()
            .await
            .unwrap_err();
        assert_eq!(err.into_service_error(), Some(expected));
    }
}
