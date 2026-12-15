package teamgaga

import (
	"fmt"
	"strings"
)

const bodyLimit = 1024

// SDKError is implemented by every error the SDK returns from an API call.
// Retryable reports whether a retry might succeed. The SDK itself never
// retries, because write APIs have no idempotency protection: retrying after a
// timeout can run the operation twice.
type SDKError interface {
	error

	// Retryable reports whether a retry might succeed: rate limiting, timeout,
	// network errors, and 5xx responses.
	Retryable() bool
}

// ConfigErrorKind names a configuration problem.
type ConfigErrorKind string

const (
	// ConfigErrorMissingToken means no Bot Token was provided.
	ConfigErrorMissingToken ConfigErrorKind = "missing_token"
	// ConfigErrorInvalidBaseURL means the service URL is not an http(s) URL.
	ConfigErrorInvalidBaseURL ConfigErrorKind = "invalid_base_url"
	// ConfigErrorInvalidTimeout means a timeout is negative.
	ConfigErrorInvalidTimeout ConfigErrorKind = "invalid_timeout"
)

// ConfigError reports a configuration problem.
type ConfigError struct {
	Kind  ConfigErrorKind
	Value string
	Cause error
}

func (e *ConfigError) Error() string {
	switch e.Kind {
	case ConfigErrorMissingToken:
		return "bot token is missing (set it explicitly or via `TGG_BOT_TOKEN`)"
	case ConfigErrorInvalidBaseURL:
		return fmt.Sprintf("base_url must start with http:// or https://, got `%s`", e.Value)
	case ConfigErrorInvalidTimeout:
		return fmt.Sprintf("timeout must not be negative, got `%s`", e.Value)
	default:
		return fmt.Sprintf("invalid configuration (%s)", e.Kind)
	}
}

// Unwrap returns the underlying cause, if any.
func (e *ConfigError) Unwrap() error { return e.Cause }

// Retryable is always false.
func (e *ConfigError) Retryable() bool { return false }

// BuildError means the request was rejected before it was sent: a parameter is
// missing or invalid. No network request was made.
type BuildError struct {
	Field  string
	Reason string
}

func (e *BuildError) Error() string {
	return fmt.Sprintf("invalid field `%s`: %s", e.Field, e.Reason)
}

// Retryable is always false.
func (e *BuildError) Retryable() bool { return false }

// UnauthorizedError means the Bot Token is invalid. Retrying will not help.
type UnauthorizedError struct{}

func (e *UnauthorizedError) Error() string { return "bot token was rejected" }

// Retryable is always false.
func (e *UnauthorizedError) Retryable() bool { return false }

// AppDisabledError means the app behind this bot has been disabled.
type AppDisabledError struct{}

func (e *AppDisabledError) Error() string { return "the app behind this bot is disabled" }

// Retryable is always false.
func (e *AppDisabledError) Retryable() bool { return false }

// RateLimitedError means the request was rate limited.
type RateLimitedError struct{}

func (e *RateLimitedError) Error() string { return "rate limited" }

// Retryable is always true.
func (e *RateLimitedError) Retryable() bool { return true }

// RequestTimeoutError means the request timed out. After a write times out, it
// may already have run on the server.
type RequestTimeoutError struct{}

func (e *RequestTimeoutError) Error() string { return "request timed out" }

// Retryable is always true.
func (e *RequestTimeoutError) Retryable() bool { return true }

// CanceledError means the caller's context was canceled before the operation
// finished.
type CanceledError struct {
	Cause error
}

func (e *CanceledError) Error() string {
	if e.Cause != nil {
		return "request canceled: " + e.Cause.Error()
	}
	return "request canceled"
}

// Unwrap returns the context error.
func (e *CanceledError) Unwrap() error { return e.Cause }

// Retryable is always false: the caller canceled on purpose.
func (e *CanceledError) Retryable() bool { return false }

// NetworkError means a connection failed or dropped.
type NetworkError struct {
	Detail string
	Cause  error
}

func (e *NetworkError) Error() string {
	if e.Detail == "" {
		return "network error"
	}
	return "network error: " + e.Detail
}

// Unwrap returns the underlying error, if any.
func (e *NetworkError) Unwrap() error { return e.Cause }

// Retryable is always true.
func (e *NetworkError) Retryable() bool { return true }

// DecodeError means the response could not be parsed.
type DecodeError struct {
	Reason string
	Body   string
	Cause  error
}

func (e *DecodeError) Error() string {
	return "failed to decode response: " + e.Reason
}

// Unwrap returns the underlying JSON error, if any.
func (e *DecodeError) Unwrap() error { return e.Cause }

// Retryable is always false.
func (e *DecodeError) Retryable() bool { return false }

// HTTPStatusError means the server returned an unexpected HTTP status and the
// body is not in the standard envelope format.
type HTTPStatusError struct {
	Status int
	Body   string
}

func (e *HTTPStatusError) Error() string {
	return fmt.Sprintf("unexpected http status %d", e.Status)
}

// Retryable reports whether the status is 5xx.
func (e *HTTPStatusError) Retryable() bool { return e.Status >= 500 }

// ServiceErrorKind names a service-error reason. The zero value,
// [ServiceKindUnhandled], means the SDK does not recognize the code yet.
type ServiceErrorKind string

const (
	// ServiceKindUnhandled is a service code the SDK does not name.
	ServiceKindUnhandled ServiceErrorKind = ""
	// ServiceKindNotFound means the channel or message does not exist, or the
	// message was retracted or deleted.
	ServiceKindNotFound ServiceErrorKind = "not_found"
	// ServiceKindChannelNotFound means the channel does not exist.
	ServiceKindChannelNotFound ServiceErrorKind = "channel_not_found"
	// ServiceKindCommandNotFound means the command does not exist.
	ServiceKindCommandNotFound ServiceErrorKind = "command_not_found"
	// ServiceKindMessageNotFound means the message does not exist, was deleted,
	// or already has reactions.
	ServiceKindMessageNotFound ServiceErrorKind = "message_not_found"
	// ServiceKindPermissionDenied means the bot lacks a permission, is not in
	// the community, or does not own the given bot ID.
	ServiceKindPermissionDenied ServiceErrorKind = "permission_denied"
	// ServiceKindInvalidCommand means the command definition is invalid.
	ServiceKindInvalidCommand ServiceErrorKind = "invalid_command"
	// ServiceKindInvalidCard means the user card contents are invalid.
	ServiceKindInvalidCard ServiceErrorKind = "invalid_card"
	// ServiceKindInvalidRequest means the parameters are invalid.
	ServiceKindInvalidRequest ServiceErrorKind = "invalid_request"
	// ServiceKindInvalidImage means the server did not accept the file: it is
	// not a JPEG, PNG, or WebP image, or it is larger than 5 MB.
	ServiceKindInvalidImage ServiceErrorKind = "invalid_image"
	// ServiceKindImageRejected means the image did not pass content review and
	// was not stored.
	ServiceKindImageRejected ServiceErrorKind = "image_rejected"
	// ServiceKindDailyLimitExceeded means the bot has used up its image uploads
	// for today. Try again tomorrow.
	ServiceKindDailyLimitExceeded ServiceErrorKind = "daily_limit_exceeded"
	// ServiceKindCircleNotFound means the channel does not exist or is not a
	// circle.
	ServiceKindCircleNotFound ServiceErrorKind = "circle_not_found"
	// ServiceKindContentRejected means the title or body of the post did not
	// pass content review.
	ServiceKindContentRejected ServiceErrorKind = "content_rejected"
	// ServiceKindSearchUnavailable means member search failed, or the page is
	// out of range.
	ServiceKindSearchUnavailable ServiceErrorKind = "search_unavailable"
	// ServiceKindBotBanned means the bot has been banned.
	ServiceKindBotBanned ServiceErrorKind = "bot_banned"
	// ServiceKindUnknownChannelType means the channel type is unknown.
	ServiceKindUnknownChannelType ServiceErrorKind = "unknown_channel_type"
	// ServiceKindUserLogoff means the other user in a direct message deleted
	// their account.
	ServiceKindUserLogoff ServiceErrorKind = "user_logoff"
	// ServiceKindTooFrequent means too many requests were made for a message.
	ServiceKindTooFrequent ServiceErrorKind = "too_frequent"
	// ServiceKindDirectMessageDisabled means the community disabled direct
	// messages.
	ServiceKindDirectMessageDisabled ServiceErrorKind = "direct_message_disabled"
	// ServiceKindBlocked means one side of a direct message blocked the other.
	ServiceKindBlocked ServiceErrorKind = "blocked"
	// ServiceKindNoSharedCommunity means the two sides of a direct message
	// share no community.
	ServiceKindNoSharedCommunity ServiceErrorKind = "no_shared_community"
	// ServiceKindNotDelivered means the server reported success but returned no
	// message ID. The SDK produces it, so Code is nil.
	ServiceKindNotDelivered ServiceErrorKind = "not_delivered"
)

// ServiceError is a service error specific to one Bot API.
type ServiceError struct {
	// Operation is the method that failed, for example "get_message".
	Operation string
	// Kind is the named reason, or ServiceKindUnhandled.
	Kind ServiceErrorKind
	// Code is the service code returned by the server. It is nil for errors the
	// SDK produces locally.
	Code *int
	// Message is the message returned by the server.
	Message string
}

func (e *ServiceError) Error() string {
	switch {
	case e.Kind == ServiceKindUnhandled && e.Code != nil:
		return fmt.Sprintf("%s: unhandled service error (code %d): %s", e.Operation, *e.Code, e.Message)
	case e.Code == nil:
		return fmt.Sprintf("%s: %s: %s", e.Operation, e.Kind, e.Message)
	default:
		return fmt.Sprintf("%s: %s (code %d): %s", e.Operation, e.Kind, *e.Code, e.Message)
	}
}

// Retryable is always false: the server rejected the request itself.
func (e *ServiceError) Retryable() bool { return false }

// ImageErrorKind names why an image could not be turned into an attachment.
type ImageErrorKind string

const (
	// ImageErrorInvalidURL means the URL cannot be parsed, or its scheme is not
	// http or https.
	ImageErrorInvalidURL ImageErrorKind = "invalid_url"
	// ImageErrorTooLarge means the image is larger than 5 MB.
	ImageErrorTooLarge ImageErrorKind = "too_large"
	// ImageErrorUnsupportedFormat means the bytes are not a JPEG, PNG, or WebP
	// image.
	ImageErrorUnsupportedFormat ImageErrorKind = "unsupported_format"
	// ImageErrorDecode means the image is damaged and cannot be decoded.
	ImageErrorDecode ImageErrorKind = "decode"
	// ImageErrorTimeout means the download timed out.
	ImageErrorTimeout ImageErrorKind = "timeout"
	// ImageErrorNetwork means a network error occurred while downloading.
	ImageErrorNetwork ImageErrorKind = "network"
	// ImageErrorHTTP means the server hosting the image returned a non-success
	// HTTP status.
	ImageErrorHTTP ImageErrorKind = "http"
)

// ImageError means an image could not be turned into an attachment. It is
// returned by [NewAttachmentFromImageBytes] and [Images.AttachmentFromURL].
type ImageError struct {
	Kind ImageErrorKind
	// Detail is extra context for invalid_url, decode, and network errors.
	Detail string
	// Status is the HTTP status of a failed download. It is set only when Kind
	// is [ImageErrorHTTP].
	Status int
	Cause  error
}

func (e *ImageError) Error() string {
	switch e.Kind {
	case ImageErrorInvalidURL:
		if e.Detail != "" {
			return "invalid image url: " + e.Detail
		}
		return "invalid image url"
	case ImageErrorTooLarge:
		return "image is larger than 5 MB"
	case ImageErrorUnsupportedFormat:
		return "only JPEG, PNG, and WebP images are supported"
	case ImageErrorDecode:
		if e.Detail != "" {
			return "failed to decode image: " + e.Detail
		}
		return "failed to decode image"
	case ImageErrorTimeout:
		return "image download timed out"
	case ImageErrorNetwork:
		if e.Detail != "" {
			return "network error while downloading image: " + e.Detail
		}
		return "network error while downloading image"
	case ImageErrorHTTP:
		return fmt.Sprintf("image download returned http status %d", e.Status)
	default:
		return fmt.Sprintf("invalid image (%s)", e.Kind)
	}
}

// Unwrap returns the underlying cause, if any.
func (e *ImageError) Unwrap() error { return e.Cause }

// Retryable reports whether a timeout, a network error, or a 5xx from the
// image host might succeed on a retry.
func (e *ImageError) Retryable() bool {
	if e.Kind == ImageErrorHTTP {
		return e.Status >= 500
	}
	return e.Kind == ImageErrorTimeout || e.Kind == ImageErrorNetwork
}

func truncateBody(body []byte) string {
	if len(body) <= bodyLimit {
		return string(body)
	}
	return strings.ToValidUTF8(string(body[:bodyLimit]), "") + "…"
}
