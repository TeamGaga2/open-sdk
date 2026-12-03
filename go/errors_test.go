package teamgaga

import (
	"context"
	"errors"
	"net/http"
	"testing"
)

func TestHTTPErrorMapping(t *testing.T) {
	tests := []struct {
		name   string
		status int
		body   string
		check  func(t *testing.T, err error)
	}{
		{
			name:   "rate limited",
			status: http.StatusTooManyRequests,
			body:   "slow down",
			check: func(t *testing.T, err error) {
				var target *RateLimitedError
				if !errors.As(err, &target) || !target.Retryable() {
					t.Fatalf("error = %#v", err)
				}
			},
		},
		{
			name:   "unauthorized status",
			status: http.StatusUnauthorized,
			body:   "",
			check: func(t *testing.T, err error) {
				var target *UnauthorizedError
				if !errors.As(err, &target) || target.Retryable() {
					t.Fatalf("error = %#v", err)
				}
			},
		},
		{
			name:   "app disabled status",
			status: http.StatusForbidden,
			body:   "",
			check: func(t *testing.T, err error) {
				var target *AppDisabledError
				if !errors.As(err, &target) {
					t.Fatalf("error = %#v", err)
				}
			},
		},
		{
			name:   "token error code",
			status: http.StatusOK,
			body:   `{"status":false,"code":1103,"message":"bad token"}`,
			check: func(t *testing.T, err error) {
				var target *UnauthorizedError
				if !errors.As(err, &target) {
					t.Fatalf("error = %#v", err)
				}
			},
		},
		{
			name:   "app disabled code",
			status: http.StatusOK,
			body:   `{"status":false,"code":4003,"message":"disabled"}`,
			check: func(t *testing.T, err error) {
				var target *AppDisabledError
				if !errors.As(err, &target) {
					t.Fatalf("error = %#v", err)
				}
			},
		},
		{
			name:   "unhandled service code",
			status: http.StatusOK,
			body:   `{"status":false,"code":9876,"message":"what"}`,
			check: func(t *testing.T, err error) {
				var target *ServiceError
				if !errors.As(err, &target) {
					t.Fatalf("error = %#v", err)
				}
				if target.Kind != ServiceKindUnhandled || target.Code == nil || *target.Code != 9876 {
					t.Errorf("service error = %+v", target)
				}
			},
		},
		{
			name:   "non-envelope http error",
			status: http.StatusBadGateway,
			body:   "bad gateway",
			check: func(t *testing.T, err error) {
				var target *HTTPStatusError
				if !errors.As(err, &target) || target.Status != http.StatusBadGateway || !target.Retryable() {
					t.Fatalf("error = %#v", err)
				}
			},
		},
		{
			name:   "invalid json on success",
			status: http.StatusOK,
			body:   "{",
			check: func(t *testing.T, err error) {
				var target *DecodeError
				if !errors.As(err, &target) {
					t.Fatalf("error = %#v", err)
				}
			},
		},
		{
			name:   "missing data",
			status: http.StatusOK,
			body:   `{"status":true}`,
			check: func(t *testing.T, err error) {
				var target *DecodeError
				if !errors.As(err, &target) {
					t.Fatalf("error = %#v", err)
				}
			},
		},
		{
			name:   "invalid data",
			status: http.StatusOK,
			body:   `{"status":true,"data":{"name":"no id"}}`,
			check: func(t *testing.T, err error) {
				var target *DecodeError
				if !errors.As(err, &target) {
					t.Fatalf("error = %#v", err)
				}
			},
		},
	}

	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
				w.WriteHeader(test.status)
				_, _ = w.Write([]byte(test.body))
			})
			_, err := client.GetMe(context.Background())
			if err == nil {
				t.Fatal("expected an error")
			}
			var sdkErr SDKError
			if !errors.As(err, &sdkErr) {
				t.Fatalf("error %T is not an SDKError", err)
			}
			test.check(t, err)
		})
	}
}

func TestBuildErrorsDoNotTouchTheNetwork(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		t.Error("the request should not be sent")
	})
	_, err := client.SendMessage(context.Background(), SendMessageParams{})
	var buildErr *BuildError
	if !errors.As(err, &buildErr) || buildErr.Field != "channel_id" {
		t.Fatalf("error = %#v", err)
	}
	if buildErr.Retryable() {
		t.Error("build errors must not be retryable")
	}
}
