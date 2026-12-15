package teamgaga

import (
	"bytes"
	"encoding/base64"
	"encoding/json"
	"errors"
	"image"
	"image/color"
	"image/jpeg"
	"image/png"
	"reflect"
	"strings"
	"testing"
)

const webpFixtureBase64 = "UklGRrIBAABXRUJQVlA4TKUBAAAvSsAYAA8w//M///MfeJAkbXvaSG7m8Q3GfYSBJekwQztm/IcZlgwnmWImn2BK7aFmBtnVir6q//8VOkFE/xm4baTIu8c48ArEo6+B3zFKYln3pqClSCKX0begFTAXFOLXHSyF8cCNcZEG4OywuA4KVVfJCiArU7GAgJI8+lJP/OKMT/fBAjevg1cYB7YVkFuWga2lyPi5I0HFy5YTpWIHg0RZpkniRVW9odHAKOwosWuOGdxIyn2OvaCDvhg/we6TwadPBPbqBV58MsLmMJ8yZnOWk8SRz4N+QoyPL+MnamzMvcE1rHNEr91F9GKZPVUcS9w7PhhH36suB9qPeYb/oLk6cuTiJ0wOK3m5h1cKjW6EVZCYMK7dxcKCBdgP9HkKr9gkAO2P8GKZGWVdIAatQa+1IDpt6qyorVwdy01xdW8Jkfk6xjEXmVQQ+HQdFr6OKhIN34dXWq0+0qr6EJSCeeVLH9+gvGTLyqM65PQ44ihzlTXxQKjKbAvshXgir7Lil9w4L2bvMycmjQcqXaMCO6BlY28i+FOLzbfI1vEqxAhotocAAA=="

func webpFixture(t *testing.T) []byte {
	t.Helper()
	data, err := base64.StdEncoding.DecodeString(webpFixtureBase64)
	if err != nil {
		t.Fatalf("decode webp fixture: %v", err)
	}
	return data
}

func gradientRGB(width, height int) *image.NRGBA {
	img := image.NewNRGBA(image.Rect(0, 0, width, height))
	for y := range height {
		for x := range width {
			img.SetNRGBA(x, y, color.NRGBA{
				R: uint8((x * 40) % 256),
				G: uint8((y * 60) % 256),
				B: 128,
				A: 255,
			})
		}
	}
	return img
}

func pngBytes(t *testing.T, width, height int) []byte {
	t.Helper()
	var buf bytes.Buffer
	if err := png.Encode(&buf, gradientRGB(width, height)); err != nil {
		t.Fatalf("encode png: %v", err)
	}
	return buf.Bytes()
}

func jpegBytes(t *testing.T, width, height int) []byte {
	t.Helper()
	var buf bytes.Buffer
	if err := jpeg.Encode(&buf, gradientRGB(width, height), nil); err != nil {
		t.Fatalf("encode jpeg: %v", err)
	}
	return buf.Bytes()
}

func blurHashPattern(width, height int) []byte {
	rgb := make([]byte, 0, width*height*3)
	maxX := max(width-1, 1)
	maxY := max(height-1, 1)
	for y := range height {
		for x := range width {
			rgb = append(rgb,
				uint8((x*255)/maxX),
				uint8((y*255)/maxY),
				uint8((x*31+y*17)%256),
			)
		}
	}
	return rgb
}

func TestBlurHashMatchesSharedVectors(t *testing.T) {
	tests := []struct {
		width  int
		height int
		want   string
	}{
		{8, 6, "LyI5e_31fKxvz4NEfUnQeUf6fTf4"},
		{32, 32, "L$HetV2swwX8l}WCjue:gIfifPfi"},
		{64, 20, "L$HVF=2Y$4SgqSWVjtaygIfifPfi"},
	}
	for _, test := range tests {
		got := blurHash(blurHashPattern(test.width, test.height), test.width, test.height, 4, 3)
		if got != test.want {
			t.Errorf("%dx%d = %q, want %q", test.width, test.height, got, test.want)
		}
	}
	red := bytes.Repeat([]byte{255, 0, 0}, 4)
	if got := blurHash(red, 2, 2, 4, 3); got != "L~TI:j|cfQ|c|c|cfQ|cfQfQfQfQ" {
		t.Errorf("solid red = %q", got)
	}
	black := bytes.Repeat([]byte{0, 0, 0}, 4)
	if got := blurHash(black, 2, 2, 4, 3); got != "L00000fQfQfQfQfQfQfQfQfQfQfQ" {
		t.Errorf("solid black = %q", got)
	}
}

func TestSniffImageFormatUsesHeaderOnly(t *testing.T) {
	tests := []struct {
		name string
		data []byte
		want imageFormat
		ok   bool
	}{
		{"jpeg", []byte{0xFF, 0xD8, 0xFF, 0xE0}, imageFormatJPEG, true},
		{"png", []byte{0x89, 'P', 'N', 'G', 0x0D, 0x0A, 0x1A, 0x0A}, imageFormatPNG, true},
		{"webp", []byte("RIFF\x00\x00\x00\x00WEBPVP8 "), imageFormatWebP, true},
		{"wav", []byte("RIFF\x00\x00\x00\x00WAVEfmt "), 0, false},
		{"gif", []byte("GIF89a"), 0, false},
		{"empty", nil, 0, false},
	}
	for _, test := range tests {
		got, ok := sniffImageFormat(test.data)
		if ok != test.ok || (ok && got != test.want) {
			t.Errorf("%s = (%v, %v), want (%v, %v)", test.name, got, ok, test.want, test.ok)
		}
	}
}

func TestFilenameForComesFromURLPath(t *testing.T) {
	tests := []struct {
		url    string
		format imageFormat
		want   string
	}{
		{"https://cdn.x/a/b/pic.webp?x=1#y", imageFormatPNG, "pic.webp"},
		{"https://cdn.x/", imageFormatPNG, "image.png"},
		{"https://cdn.x", imageFormatPNG, "image.png"},
		{"https://cdn.x/a/", imageFormatJPEG, "image.jpg"},
	}
	for _, test := range tests {
		if got := filenameFor(test.url, test.format); got != test.want {
			t.Errorf("filenameFor(%q) = %q, want %q", test.url, got, test.want)
		}
	}
}

func TestAttachmentFromImageBytesFillsMetadata(t *testing.T) {
	tests := []struct {
		name        string
		data        []byte
		contentType string
		filename    string
		width       uint32
		height      uint32
	}{
		{"png", pngBytes(t, 40, 30), "image/png", "image.png", 40, 30},
		{"jpeg", jpegBytes(t, 40, 30), "image/jpeg", "image.jpg", 40, 30},
		{"webp", webpFixture(t), "image/webp", "image.webp", 75, 100},
	}
	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			attachment, err := NewAttachmentFromImageBytes("https://cdn.test", test.data)
			if err != nil {
				t.Fatalf("NewAttachmentFromImageBytes: %v", err)
			}
			if attachment.Filename != test.filename {
				t.Errorf("filename = %q", attachment.Filename)
			}
			if attachment.URL != "https://cdn.test" {
				t.Errorf("url = %q", attachment.URL)
			}
			if int(attachment.Size) != len(test.data) {
				t.Errorf("size = %d, want %d", attachment.Size, len(test.data))
			}
			if attachment.ContentType == nil || *attachment.ContentType != test.contentType {
				t.Errorf("content_type = %v", attachment.ContentType)
			}
			if attachment.Width == nil || *attachment.Width != test.width ||
				attachment.Height == nil || *attachment.Height != test.height {
				t.Errorf("dimensions = %v x %v", attachment.Width, attachment.Height)
			}
			if attachment.BlurHash == nil || len(*attachment.BlurHash) != 28 || !strings.HasPrefix(*attachment.BlurHash, "L") {
				t.Errorf("blur_hash = %v", attachment.BlurHash)
			}
		})
	}
}

func TestAttachmentFromImageBytesTakesFilenameFromURL(t *testing.T) {
	attachment, err := NewAttachmentFromImageBytes("https://cdn.test/attachments/x-1.png?v=2", pngBytes(t, 6, 4))
	if err != nil {
		t.Fatalf("NewAttachmentFromImageBytes: %v", err)
	}
	if attachment.Filename != "x-1.png" {
		t.Errorf("filename = %q", attachment.Filename)
	}
}

func TestAttachmentFromImageBytesShrinksLargeImages(t *testing.T) {
	attachment, err := NewAttachmentFromImageBytes("https://cdn.test", pngBytes(t, 200, 100))
	if err != nil {
		t.Fatalf("NewAttachmentFromImageBytes: %v", err)
	}
	if attachment.BlurHash == nil || len(*attachment.BlurHash) != 28 {
		t.Errorf("blur_hash = %v", attachment.BlurHash)
	}
}

func TestAttachmentFromImageBytesRejectsBadInput(t *testing.T) {
	_, err := NewAttachmentFromImageBytes("https://x/a.gif", []byte("GIF89a"))
	var imageErr *ImageError
	if !errors.As(err, &imageErr) || imageErr.Kind != ImageErrorUnsupportedFormat {
		t.Fatalf("gif error = %#v", err)
	}

	truncated := pngBytes(t, 6, 4)
	truncated = truncated[:20]
	_, err = NewAttachmentFromImageBytes("https://x/a.png", truncated)
	if !errors.As(err, &imageErr) || imageErr.Kind != ImageErrorDecode {
		t.Fatalf("truncated error = %#v", err)
	}

	huge := append(pngBytes(t, 6, 4), make([]byte, MaxImageBytes)...)
	_, err = NewAttachmentFromImageBytes("https://x/a.png", huge)
	if !errors.As(err, &imageErr) || imageErr.Kind != ImageErrorTooLarge {
		t.Fatalf("huge error = %#v", err)
	}
}

func TestAttachmentSerializesBlurHash(t *testing.T) {
	attachment, err := NewAttachmentFromImageBytes("https://cdn.test/a.png", pngBytes(t, 6, 4))
	if err != nil {
		t.Fatalf("NewAttachmentFromImageBytes: %v", err)
	}
	encoded, err := json.Marshal(attachment)
	if err != nil {
		t.Fatalf("marshal: %v", err)
	}
	var value map[string]any
	if err := json.Unmarshal(encoded, &value); err != nil {
		t.Fatalf("unmarshal map: %v", err)
	}
	if value["blur_hash"] != *attachment.BlurHash || value["content_type"] != "image/png" {
		t.Errorf("json = %s", encoded)
	}
	var back Attachment
	if err := json.Unmarshal(encoded, &back); err != nil {
		t.Fatalf("unmarshal attachment: %v", err)
	}
	if !reflect.DeepEqual(back, attachment) {
		t.Errorf("round trip = %#v, want %#v", back, attachment)
	}

	plain := NewAttachment("a.txt", "https://x/a.txt", 1)
	encoded, err = json.Marshal(plain)
	if err != nil {
		t.Fatalf("marshal plain: %v", err)
	}
	if bytes.Contains(encoded, []byte("blur_hash")) {
		t.Errorf("plain attachment = %s", encoded)
	}
}
