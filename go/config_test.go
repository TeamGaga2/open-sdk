package teamgaga

import (
	"encoding/json"
	"errors"
	"fmt"
	"log/slog"
	"net/http"
	"strings"
	"testing"
	"time"
)

func TestNewConfigDefaultsAndRedaction(t *testing.T) {
	cfg, err := NewConfig(ConfigOptions{Token: "  Bot secret  "})
	if err != nil {
		t.Fatalf("NewConfig: %v", err)
	}
	if cfg.BaseURL != DefaultBaseURL {
		t.Errorf("BaseURL = %q, want %q", cfg.BaseURL, DefaultBaseURL)
	}
	if cfg.Timeout != DefaultTimeout || cfg.ConnectTimeout != DefaultConnectTimeout {
		t.Errorf("timeouts = %s/%s, want %s/%s", cfg.Timeout, cfg.ConnectTimeout, DefaultTimeout, DefaultConnectTimeout)
	}
	if cfg.HTTPClient == nil || cfg.Logger == nil {
		t.Fatal("dependencies were not defaulted")
	}
	if cfg.Token.authorization() != "Bot secret" {
		t.Errorf("authorization = %q", cfg.Token.authorization())
	}
	if printed := fmt.Sprintf("%v %#v %s", cfg, cfg, cfg.Token); strings.Contains(printed, "secret") {
		t.Fatalf("token leaked: %s", printed)
	}
	encoded, err := json.Marshal(cfg.Token)
	if err != nil {
		t.Fatalf("marshal token: %v", err)
	}
	if string(encoded) != `"Token(***)"` {
		t.Errorf("token JSON = %s", encoded)
	}
}

func TestNewConfigRejectsBadValues(t *testing.T) {
	tests := []struct {
		name string
		opts ConfigOptions
		kind ConfigErrorKind
	}{
		{"missing token", ConfigOptions{}, ConfigErrorMissingToken},
		{"bad base url", ConfigOptions{Token: "t", BaseURL: "ftp://example.com"}, ConfigErrorInvalidBaseURL},
		{"negative timeout", ConfigOptions{Token: "t", Timeout: -time.Second}, ConfigErrorInvalidTimeout},
		{"negative connect timeout", ConfigOptions{Token: "t", ConnectTimeout: -time.Second}, ConfigErrorInvalidTimeout},
	}
	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			_, err := NewConfig(test.opts)
			if err == nil {
				t.Fatal("expected an error")
			}
			var configErr *ConfigError
			if !errors.As(err, &configErr) {
				t.Fatalf("error = %T, want *ConfigError", err)
			}
			if configErr.Kind != test.kind {
				t.Errorf("kind = %q, want %q", configErr.Kind, test.kind)
			}
			var sdkErr SDKError
			if !errors.As(err, &sdkErr) || sdkErr.Retryable() {
				t.Errorf("config errors must be non-retryable SDKErrors")
			}
		})
	}
}

func TestNewConfigKeepsInjectedDependencies(t *testing.T) {
	httpClient := &http.Client{}
	logger := slog.New(slog.DiscardHandler)
	cfg, err := NewConfig(ConfigOptions{
		Token:      "t",
		BaseURL:    "https://example.com/api/",
		HTTPClient: httpClient,
		Logger:     logger,
	})
	if err != nil {
		t.Fatalf("NewConfig: %v", err)
	}
	if cfg.BaseURL != "https://example.com/api" {
		t.Errorf("BaseURL = %q, want the trailing slash removed", cfg.BaseURL)
	}
	if cfg.HTTPClient != httpClient || cfg.Logger != logger {
		t.Error("injected dependencies were replaced")
	}
}

func TestLoadConfigFromEnv(t *testing.T) {
	t.Setenv(EnvToken, "")
	if _, err := LoadConfigFromEnv(); err == nil {
		t.Fatal("expected an error without a token")
	}

	t.Setenv(EnvToken, "Bot env-token")
	t.Setenv(EnvBaseURL, "http://localhost:9000/api")
	cfg, err := LoadConfigFromEnv()
	if err != nil {
		t.Fatalf("LoadConfigFromEnv: %v", err)
	}
	if cfg.Token.authorization() != "Bot env-token" {
		t.Errorf("authorization = %q", cfg.Token.authorization())
	}
	if cfg.BaseURL != "http://localhost:9000/api" {
		t.Errorf("BaseURL = %q", cfg.BaseURL)
	}

	t.Setenv(EnvBaseURL, "")
	cfg, err = LoadConfigFromEnv()
	if err != nil {
		t.Fatalf("LoadConfigFromEnv: %v", err)
	}
	if cfg.BaseURL != DefaultBaseURL {
		t.Errorf("BaseURL = %q, want the default", cfg.BaseURL)
	}
}
