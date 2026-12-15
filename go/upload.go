package teamgaga

import (
	"context"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"strings"
)

// UploadImageParams holds the arguments for [Images.UploadImage].
type UploadImageParams struct {
	// Image is the image bytes. Required. JPEG, PNG, or WebP, up to 5 MB.
	Image []byte
	// Filename is sent with the upload. It defaults to image.<ext>. The server
	// names the stored file itself, so this does not affect the URL.
	Filename *string
}

var uploadImageErrorKinds = map[int]ServiceErrorKind{
	1003: ServiceKindInvalidImage,
	1011: ServiceKindImageRejected,
	1012: ServiceKindDailyLimitExceeded,
}

// UploadImage uploads an image. POST /bot/v1/upload/images
//
// Only JPEG, PNG, and WebP are accepted, up to 5 MB. The platform reviews every
// image and rejects the ones that break its content rules. Each bot may upload a
// limited number of images per day (10 by default); that limit surfaces as
// [ServiceKindDailyLimitExceeded] (code 1012), not [RateLimitedError].
//
// The result holds only the URL. To post the image, turn it into an attachment
// with [NewAttachmentFromImageBytes] or [Images.AttachmentFromURL].
func (c *client) UploadImage(ctx context.Context, params UploadImageParams) (UploadedImage, error) {
	if params.Image == nil {
		return UploadedImage{}, &BuildError{Field: "image", Reason: "is required"}
	}
	if len(params.Image) > MaxImageBytes {
		return UploadedImage{}, &BuildError{Field: "image", Reason: "must be at most 5 MB"}
	}
	format, ok := sniffImageFormat(params.Image)
	if !ok {
		return UploadedImage{}, &BuildError{Field: "image", Reason: "must be a JPEG, PNG, or WebP image"}
	}
	filename := "image." + format.extension()
	if params.Filename != nil {
		filename = *params.Filename
	}
	data, err := c.doMultipart(
		ctx,
		"upload_image",
		"/v1/upload/images",
		"file",
		filename,
		format.contentType(),
		params.Image,
		uploadImageErrorKinds,
	)
	if err != nil {
		return UploadedImage{}, err
	}
	uploaded, err := decodeData[UploadedImage](data)
	if err != nil {
		return UploadedImage{}, err
	}
	return uploaded, nil
}

// AttachmentFromURL downloads an image and builds an attachment for it.
//
// The size, MIME type, dimensions, and blur hash are computed from the downloaded
// bytes. Only http and https URLs are accepted, the image must be JPEG, PNG, or
// WebP, and the download stops with [ImageErrorTooLarge] past 5 MB. The whole
// download shares the client's request timeout. The Bot Token is not sent to
// the host.
//
// The SDK requests whatever URL you pass. Do not pass a URL supplied by an
// untrusted user without checking where it points.
//
// If you already hold the bytes, such as from [Images.UploadImage], use
// [NewAttachmentFromImageBytes] instead and skip the download.
func (c *client) AttachmentFromURL(ctx context.Context, rawURL string) (Attachment, error) {
	data, err := c.downloadImage(ctx, rawURL)
	if err != nil {
		return Attachment{}, err
	}
	return NewAttachmentFromImageBytes(rawURL, data)
}

func (c *client) downloadImage(ctx context.Context, rawURL string) ([]byte, error) {
	parsed, err := url.Parse(rawURL)
	if err != nil {
		return nil, &ImageError{
			Kind:   ImageErrorInvalidURL,
			Detail: err.Error(),
			Cause:  err,
		}
	}
	if (parsed.Scheme != "http" && parsed.Scheme != "https") || parsed.Host == "" {
		return nil, &ImageError{
			Kind:   ImageErrorInvalidURL,
			Detail: "only http and https are supported",
		}
	}

	requestCtx := ctx
	if c.config.Timeout > 0 {
		var cancel context.CancelFunc
		requestCtx, cancel = context.WithTimeout(ctx, c.config.Timeout)
		defer cancel()
	}
	req, err := http.NewRequestWithContext(requestCtx, http.MethodGet, parsed.String(), nil)
	if err != nil {
		return nil, &ImageError{
			Kind:   ImageErrorInvalidURL,
			Detail: err.Error(),
			Cause:  err,
		}
	}
	// No Authorization header: the Bot Token must never reach a third-party host.
	req.Header.Set("User-Agent", UserAgent)
	c.config.Logger.Debug("teamgaga image download", "host", parsed.Host)

	resp, err := c.http.Do(req)
	if err != nil {
		return nil, mapImageTransportError(err)
	}
	defer resp.Body.Close()

	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		return nil, &ImageError{Kind: ImageErrorHTTP, Status: resp.StatusCode}
	}
	if resp.ContentLength > MaxImageBytes {
		return nil, &ImageError{Kind: ImageErrorTooLarge}
	}
	data, err := io.ReadAll(io.LimitReader(resp.Body, MaxImageBytes+1))
	if err != nil {
		return nil, mapImageTransportError(err)
	}
	if len(data) > MaxImageBytes {
		return nil, &ImageError{Kind: ImageErrorTooLarge}
	}
	return data, nil
}

func mapImageTransportError(err error) error {
	if errors.Is(err, context.DeadlineExceeded) {
		return &ImageError{Kind: ImageErrorTimeout, Cause: err}
	}
	if errors.Is(err, context.Canceled) {
		return &ImageError{Kind: ImageErrorNetwork, Detail: err.Error(), Cause: err}
	}
	if netErr, ok := errors.AsType[net.Error](err); ok && netErr.Timeout() {
		return &ImageError{Kind: ImageErrorTimeout, Cause: err}
	}
	detail := err.Error()
	if urlErr, ok := errors.AsType[*url.Error](err); ok {
		detail = strings.TrimPrefix(urlErr.Error(), "Get "+urlErr.URL+": ")
	}
	return &ImageError{Kind: ImageErrorNetwork, Detail: detail, Cause: err}
}

func escapeMultipartValue(value string) string {
	value = strings.NewReplacer("\r", "", "\n", "").Replace(value)
	value = strings.ReplaceAll(value, `\`, `\\`)
	value = strings.ReplaceAll(value, `"`, `\"`)
	return value
}

func multipartContentDisposition(fieldName, filename string) string {
	return fmt.Sprintf(
		`form-data; name="%s"; filename="%s"`,
		escapeMultipartValue(fieldName),
		escapeMultipartValue(filename),
	)
}
