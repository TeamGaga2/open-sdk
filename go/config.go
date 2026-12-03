package teamgaga

import (
	"fmt"
	"log/slog"
	"net"
	"net/http"
	"net/url"
	"os"
	"strings"
	"time"
)

const (
	// DefaultBaseURL is the production service URL. It must include the /api
	// prefix; the gateway only forwards requests under that path.
	DefaultBaseURL = "https://open.teamgaga.com/api"

	// DefaultTimeout is the overall timeout for one HTTP request.
	DefaultTimeout = 30 * time.Second

	// DefaultConnectTimeout is the timeout for establishing a connection.
	DefaultConnectTimeout = 10 * time.Second

	// EnvToken is the environment variable that holds the Bot Token.
	EnvToken = "TGG_BOT_TOKEN"

	// EnvBaseURL is the environment variable that holds the service URL.
	EnvBaseURL = "TGG_BASE_URL"
)

// Token is a Bot Token. Its value is never printed: String and MarshalJSON
// both return "Token(***)".
type Token struct {
	value string
}

// NewToken wraps a token. The value may or may not include the "Bot " prefix.
func NewToken(raw string) Token {
	raw = strings.TrimSpace(raw)
	raw = strings.TrimSpace(strings.TrimPrefix(raw, "Bot "))
	return Token{value: raw}
}

// IsZero reports whether the token is empty.
func (t Token) IsZero() bool { return t.value == "" }

// String returns a redacted representation.
func (t Token) String() string { return "Token(***)" }

// GoString returns a redacted representation for %#v.
func (t Token) GoString() string { return "Token(***)" }

// MarshalJSON never emits the secret.
func (t Token) MarshalJSON() ([]byte, error) { return []byte(`"Token(***)"`), nil }

func (t Token) authorization() string { return "Bot " + t.value }

// Config is the client configuration. Build it with [NewConfig] or
// [LoadConfigFromEnv], or fill it in and pass it to [NewClientWithConfig].
//
// HTTPClient and Logger are dependencies: when nil, the constructor creates a
// private HTTP client with the configured timeouts and a logger that discards
// output. No package-level state is used.
type Config struct {
	// Token authenticates every request. Required.
	Token Token
	// BaseURL is the service URL, including the /api prefix. Defaults to
	// [DefaultBaseURL].
	BaseURL string
	// Timeout bounds one HTTP request. Defaults to [DefaultTimeout].
	Timeout time.Duration
	// ConnectTimeout bounds connection establishment. Defaults to
	// [DefaultConnectTimeout].
	ConnectTimeout time.Duration
	// HTTPClient is the transport. When nil, the constructor builds one.
	HTTPClient *http.Client
	// Logger receives warnings and debug messages. When nil, output is
	// discarded. Use slog.New(slog.DiscardHandler) for the same behavior.
	Logger *slog.Logger
}

// String prints the configuration without the token.
func (c Config) String() string {
	return fmt.Sprintf(
		"Config{BaseURL:%q, Timeout:%s, ConnectTimeout:%s}",
		c.BaseURL, c.Timeout, c.ConnectTimeout,
	)
}

// GoString prints the configuration without the token.
func (c Config) GoString() string { return c.String() }

// ConfigOptions describes a new [Config] in plain values.
type ConfigOptions struct {
	Token          string
	BaseURL        string
	Timeout        time.Duration
	ConnectTimeout time.Duration
	HTTPClient     *http.Client
	Logger         *slog.Logger
}

// NewConfig validates options and applies defaults.
func NewConfig(opts ConfigOptions) (Config, error) {
	return finalizeConfig(Config{
		Token:          NewToken(opts.Token),
		BaseURL:        opts.BaseURL,
		Timeout:        opts.Timeout,
		ConnectTimeout: opts.ConnectTimeout,
		HTTPClient:     opts.HTTPClient,
		Logger:         opts.Logger,
	})
}

// LoadConfigFromEnv reads TGG_BOT_TOKEN and TGG_BASE_URL. A missing token is an
// error; a missing or empty base URL selects [DefaultBaseURL].
func LoadConfigFromEnv() (Config, error) {
	token, ok := os.LookupEnv(EnvToken)
	if !ok || strings.TrimSpace(token) == "" {
		return Config{}, &ConfigError{Kind: ConfigErrorMissingToken}
	}
	cfg := Config{Token: NewToken(token)}
	if base, ok := os.LookupEnv(EnvBaseURL); ok && strings.TrimSpace(base) != "" {
		cfg.BaseURL = base
	}
	return finalizeConfig(cfg)
}

func finalizeConfig(cfg Config) (Config, error) {
	if cfg.Token.IsZero() {
		return Config{}, &ConfigError{Kind: ConfigErrorMissingToken}
	}

	cfg.BaseURL = strings.TrimSpace(cfg.BaseURL)
	if cfg.BaseURL == "" {
		cfg.BaseURL = DefaultBaseURL
	}
	cfg.BaseURL = strings.TrimRight(cfg.BaseURL, "/")
	parsed, err := url.Parse(cfg.BaseURL)
	if err != nil || (parsed.Scheme != "http" && parsed.Scheme != "https") || parsed.Host == "" {
		return Config{}, &ConfigError{Kind: ConfigErrorInvalidBaseURL, Value: cfg.BaseURL, Cause: err}
	}

	switch {
	case cfg.Timeout == 0:
		cfg.Timeout = DefaultTimeout
	case cfg.Timeout < 0:
		return Config{}, &ConfigError{Kind: ConfigErrorInvalidTimeout, Value: cfg.Timeout.String()}
	}
	switch {
	case cfg.ConnectTimeout == 0:
		cfg.ConnectTimeout = DefaultConnectTimeout
	case cfg.ConnectTimeout < 0:
		return Config{}, &ConfigError{Kind: ConfigErrorInvalidTimeout, Value: cfg.ConnectTimeout.String()}
	}

	if cfg.Logger == nil {
		cfg.Logger = slog.New(slog.DiscardHandler)
	}
	if !strings.HasSuffix(cfg.BaseURL, "/api") {
		cfg.Logger.Warn(
			"base_url does not end with `/api`; the gateway only forwards requests under `/api`",
			"base_url", cfg.BaseURL,
		)
	}
	if cfg.HTTPClient == nil {
		cfg.HTTPClient = newHTTPClient(cfg.Timeout, cfg.ConnectTimeout)
	}
	return cfg, nil
}

func newHTTPClient(timeout, connectTimeout time.Duration) *http.Client {
	dialer := &net.Dialer{Timeout: connectTimeout, KeepAlive: 30 * time.Second}
	transport := &http.Transport{
		Proxy:                 http.ProxyFromEnvironment,
		DialContext:           dialer.DialContext,
		ForceAttemptHTTP2:     true,
		MaxIdleConns:          100,
		IdleConnTimeout:       90 * time.Second,
		TLSHandshakeTimeout:   connectTimeout,
		ExpectContinueTimeout: time.Second,
	}
	return &http.Client{Timeout: timeout, Transport: transport}
}
