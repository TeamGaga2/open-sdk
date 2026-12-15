package teamgaga

import (
	"bytes"
	"context"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"strconv"
	"strings"
	"testing"
	"time"
)

func TestUploadImageSendsMultipartFile(t *testing.T) {
	image := pngBytes(t, 6, 4)
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost || r.URL.Path != "/api/bot/v1/upload/images" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		contentType := r.Header.Get("Content-Type")
		if !strings.HasPrefix(contentType, "multipart/form-data; boundary=") {
			t.Errorf("Content-Type = %q", contentType)
		}
		body, err := io.ReadAll(r.Body)
		if err != nil {
			t.Fatalf("read body: %v", err)
		}
		if !strings.Contains(string(body), `Content-Disposition: form-data; name="file"; filename="image.png"`) {
			t.Errorf("body = %s", body)
		}
		if !strings.Contains(string(body), "Content-Type: image/png") {
			t.Errorf("body = %s", body)
		}
		if !bytes.Contains(body, image) {
			t.Error("body does not contain the image bytes")
		}
		writeSuccess(t, w, map[string]any{
			"url":            "https://s3/images/a.png",
			"path":           "images/a.png",
			"cloudfront_url": "https://cdn/images/a.png",
			"md5":            "abc",
		})
	})
	uploaded, err := client.UploadImage(context.Background(), UploadImageParams{Image: image})
	if err != nil {
		t.Fatalf("UploadImage: %v", err)
	}
	if uploaded.URL != "https://s3/images/a.png" || uploaded.Path != "images/a.png" || uploaded.MD5 != "abc" {
		t.Errorf("uploaded = %+v", uploaded)
	}
	if uploaded.BestURL() != "https://cdn/images/a.png" {
		t.Errorf("BestURL = %q", uploaded.BestURL())
	}
}

func TestUploadImageUsesFilenameAndFallsBackToOriginURL(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		body, err := io.ReadAll(r.Body)
		if err != nil {
			t.Fatalf("read body: %v", err)
		}
		if !strings.Contains(string(body), `filename="cat.jpg"`) {
			t.Errorf("body = %s", body)
		}
		if !strings.Contains(string(body), "Content-Type: image/jpeg") {
			t.Errorf("body = %s", body)
		}
		writeSuccess(t, w, map[string]any{
			"url":  "https://s3/a.jpg",
			"path": "a.jpg",
			"md5":  "m",
		})
	})
	filename := "cat.jpg"
	uploaded, err := client.UploadImage(context.Background(), UploadImageParams{
		Image:    jpegBytes(t, 4, 4),
		Filename: &filename,
	})
	if err != nil {
		t.Fatalf("UploadImage: %v", err)
	}
	if uploaded.CloudfrontURL != nil {
		t.Errorf("cloudfront_url = %v", uploaded.CloudfrontURL)
	}
	if uploaded.BestURL() != "https://s3/a.jpg" {
		t.Errorf("BestURL = %q", uploaded.BestURL())
	}
}

func TestUploadImageValidatesLocally(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		t.Error("the request should not be sent")
	})
	_, err := client.UploadImage(context.Background(), UploadImageParams{})
	var buildErr *BuildError
	if !errors.As(err, &buildErr) || buildErr.Field != "image" {
		t.Fatalf("missing image error = %#v", err)
	}

	_, err = client.UploadImage(context.Background(), UploadImageParams{Image: []byte("GIF89a....")})
	if !errors.As(err, &buildErr) || buildErr.Field != "image" {
		t.Fatalf("bad format error = %#v", err)
	}

	huge := append(pngBytes(t, 6, 4), make([]byte, MaxImageBytes)...)
	_, err = client.UploadImage(context.Background(), UploadImageParams{Image: huge})
	if !errors.As(err, &buildErr) || buildErr.Field != "image" {
		t.Fatalf("too large error = %#v", err)
	}
}

func TestUploadImageServiceErrors(t *testing.T) {
	tests := []struct {
		code int
		kind ServiceErrorKind
	}{
		{1003, ServiceKindInvalidImage},
		{1011, ServiceKindImageRejected},
		{1012, ServiceKindDailyLimitExceeded},
	}
	for _, test := range tests {
		t.Run(strconv.Itoa(test.code), func(t *testing.T) {
			client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
				writeEnvelope(w, http.StatusOK, test.code, "nope")
			})
			_, err := client.UploadImage(context.Background(), UploadImageParams{Image: pngBytes(t, 6, 4)})
			var serviceErr *ServiceError
			if !errors.As(err, &serviceErr) || serviceErr.Kind != test.kind || serviceErr.Operation != "upload_image" {
				t.Fatalf("error = %#v", err)
			}
			var rateLimited *RateLimitedError
			if errors.As(err, &rateLimited) {
				t.Fatal("daily image limit must not be a rate-limit error")
			}
		})
	}
}

func TestAttachmentFromURLDownloadsWithoutBotToken(t *testing.T) {
	image := webpFixture(t)
	client, baseURL := testClientWithURL(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodGet || r.URL.Path != "/files/pic.webp" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		if r.Header.Get("Authorization") != "" {
			t.Errorf("Authorization = %q", r.Header.Get("Authorization"))
		}
		if r.Header.Get("User-Agent") != UserAgent {
			t.Errorf("User-Agent = %q", r.Header.Get("User-Agent"))
		}
		_, _ = w.Write(image)
	})
	url := baseURL + "/files/pic.webp"
	attachment, err := client.AttachmentFromURL(context.Background(), url)
	if err != nil {
		t.Fatalf("AttachmentFromURL: %v", err)
	}
	if attachment.URL != url || attachment.Filename != "pic.webp" {
		t.Errorf("attachment = %+v", attachment)
	}
	if int(attachment.Size) != len(image) {
		t.Errorf("size = %d", attachment.Size)
	}
	if attachment.ContentType == nil || *attachment.ContentType != "image/webp" {
		t.Errorf("content_type = %v", attachment.ContentType)
	}
	if attachment.Width == nil || *attachment.Width != 75 || attachment.Height == nil || *attachment.Height != 100 {
		t.Errorf("dimensions = %v x %v", attachment.Width, attachment.Height)
	}
	if attachment.BlurHash == nil {
		t.Error("blur_hash is nil")
	}
}

func TestAttachmentFromURLRejectsBadURLsAndResponses(t *testing.T) {
	client, baseURL := testClientWithURL(t, func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/missing":
			w.WriteHeader(http.StatusNotFound)
		case "/broken":
			w.WriteHeader(http.StatusInternalServerError)
		case "/page":
			_, _ = w.Write([]byte("<html>"))
		case "/huge":
			_, _ = w.Write(make([]byte, MaxImageBytes+1))
		default:
			t.Errorf("unexpected path %s", r.URL.Path)
		}
	})

	for _, rawURL := range []string{"ftp://x/a.png", "file:///etc/passwd", "not a url"} {
		_, err := client.AttachmentFromURL(context.Background(), rawURL)
		var imageErr *ImageError
		if !errors.As(err, &imageErr) || imageErr.Kind != ImageErrorInvalidURL {
			t.Errorf("%q error = %#v", rawURL, err)
		}
	}

	var imageErr *ImageError
	_, err := client.AttachmentFromURL(context.Background(), baseURL+"/missing")
	if !errors.As(err, &imageErr) || imageErr.Kind != ImageErrorHTTP || imageErr.Status != http.StatusNotFound || imageErr.Retryable() {
		t.Errorf("404 error = %#v", err)
	}

	_, err = client.AttachmentFromURL(context.Background(), baseURL+"/broken")
	if !errors.As(err, &imageErr) || imageErr.Kind != ImageErrorHTTP || imageErr.Status != http.StatusInternalServerError || !imageErr.Retryable() {
		t.Errorf("500 error = %#v", err)
	}

	_, err = client.AttachmentFromURL(context.Background(), baseURL+"/page")
	if !errors.As(err, &imageErr) || imageErr.Kind != ImageErrorUnsupportedFormat {
		t.Errorf("html error = %#v", err)
	}

	_, err = client.AttachmentFromURL(context.Background(), baseURL+"/huge")
	if !errors.As(err, &imageErr) || imageErr.Kind != ImageErrorTooLarge {
		t.Errorf("huge error = %#v", err)
	}
}

func TestAttachmentFromURLMapsTimeoutAndNetworkErrors(t *testing.T) {
	slow := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		select {
		case <-time.After(200 * time.Millisecond):
		case <-r.Context().Done():
		}
	}))
	t.Cleanup(slow.Close)
	cfg, err := NewConfig(ConfigOptions{
		Token:   testToken,
		BaseURL: slow.URL + "/api",
		Timeout: 30 * time.Millisecond,
	})
	if err != nil {
		t.Fatalf("NewConfig: %v", err)
	}
	client, err := NewClientWithConfig(cfg)
	if err != nil {
		t.Fatalf("NewClientWithConfig: %v", err)
	}
	_, err = client.AttachmentFromURL(context.Background(), slow.URL+"/slow")
	var imageErr *ImageError
	if !errors.As(err, &imageErr) || imageErr.Kind != ImageErrorTimeout || !imageErr.Retryable() {
		t.Fatalf("timeout error = %#v", err)
	}

	gone := httptest.NewServer(http.NotFoundHandler())
	goneURL := gone.URL
	gone.Close()
	_, err = client.AttachmentFromURL(context.Background(), goneURL+"/x.png")
	if !errors.As(err, &imageErr) || imageErr.Kind != ImageErrorNetwork || !imageErr.Retryable() {
		t.Fatalf("network error = %#v", err)
	}
}
