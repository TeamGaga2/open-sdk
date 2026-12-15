package teamgaga

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"testing"
)

const testToken = "test-token"

func testClient(t *testing.T, handler http.HandlerFunc) Client {
	t.Helper()
	client, _ := testClientWithURL(t, handler)
	return client
}

func testClientWithURL(t *testing.T, handler http.HandlerFunc) (Client, string) {
	t.Helper()
	server := httptest.NewServer(handler)
	t.Cleanup(server.Close)
	cfg, err := NewConfig(ConfigOptions{
		Token:   testToken,
		BaseURL: server.URL + "/api",
	})
	if err != nil {
		t.Fatalf("NewConfig: %v", err)
	}
	client, err := NewClientWithConfig(cfg)
	if err != nil {
		t.Fatalf("NewClientWithConfig: %v", err)
	}
	return client, server.URL
}

func writeSuccess(t *testing.T, w http.ResponseWriter, data any) {
	t.Helper()
	payload, err := json.Marshal(map[string]any{
		"status":  true,
		"code":    0,
		"message": "",
		"data":    data,
	})
	if err != nil {
		t.Fatalf("marshal envelope: %v", err)
	}
	w.Header().Set("Content-Type", "application/json")
	_, _ = w.Write(payload)
}

func writeEnvelope(w http.ResponseWriter, status int, code int, message string) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(map[string]any{
		"status":  false,
		"code":    code,
		"message": message,
	})
}

func requireJSONField[T any](t *testing.T, body map[string]any, name string) T {
	t.Helper()
	raw, ok := body[name]
	if !ok {
		t.Fatalf("body is missing field %q: %#v", name, body)
	}
	value, ok := raw.(T)
	if !ok {
		t.Fatalf("field %q has type %T, want %T", name, raw, *new(T))
	}
	return value
}
