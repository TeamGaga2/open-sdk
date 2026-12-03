package teamgaga

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"math/rand/v2"
	"net"
	"net/http"
	"net/url"
	"strings"
	"sync"
	"time"

	"github.com/gorilla/websocket"
)

const (
	// DefaultPushIdleTimeout is how long the connection may go without any
	// frame before it is treated as dead. The server sends a heartbeat every 30
	// seconds, and pings count as activity.
	DefaultPushIdleTimeout = 90 * time.Second
	// MaxPushReconnectDelay is the upper bound on the reconnect delay.
	MaxPushReconnectDelay = 60 * time.Second
	// MaxPushBatchLimit is the most items the server pulls in one batch.
	MaxPushBatchLimit uint32 = 500
)

const (
	pushBuffer      = 256
	pongTimeout     = 5 * time.Second
	codePushMissing = 1002
	codePushLimit   = 4301
)

// PushFilter selects which content to receive.
type PushFilter int

const (
	// PushFilterAll receives messages and events.
	PushFilterAll PushFilter = iota
	// PushFilterMessages receives messages only.
	PushFilterMessages
	// PushFilterEvents receives events only.
	PushFilterEvents
)

// PushOptions tunes a push connection. The zero value uses the defaults.
type PushOptions struct {
	// Filter selects messages, events, or both. The zero value is
	// [PushFilterAll].
	Filter PushFilter
	// BatchLimit is how many items the server pulls at once, clamped to
	// 1..[MaxPushBatchLimit]. Nil lets the server decide.
	BatchLimit *uint32
	// IdleTimeout is how long with no frame before the connection is treated
	// as dead. Zero selects [DefaultPushIdleTimeout].
	IdleTimeout time.Duration
}

// PushStream is one push connection.
//
// A bot should keep only one push connection at a time: a new connection takes
// over the old one and the server closes it, so two instances of the same bot
// kick each other off. Content produced while disconnected is queued by the
// platform (up to 10000 items per bot) and delivered after reconnect.
//
// Delivery is at most once: an item is removed from the queue when it is read,
// so a crash loses anything not yet handled.
type PushStream interface {
	// Next waits for the next item. It returns [io.EOF] once the stream has
	// ended, including after an unrecoverable error has been returned. A
	// canceled or expired ctx stops the wait with the ctx error, but the stream
	// stays open.
	Next(ctx context.Context) (PushEvent, error)
	// Close closes the connection and stops reconnecting. It does not block
	// waiting for the background goroutine. It is safe to call more than once.
	Close() error
}

// PushErrorKind names a push failure.
type PushErrorKind string

const (
	// PushKindUnauthorized means the Bot Token was rejected. Not retried.
	PushKindUnauthorized PushErrorKind = "unauthorized"
	// PushKindAppDisabled means the app behind this bot is disabled. Not
	// retried.
	PushKindAppDisabled PushErrorKind = "app_disabled"
	// PushKindPushDisabled means push is not enabled on this server. Not
	// retried.
	PushKindPushDisabled PushErrorKind = "push_disabled"
	// PushKindConnectionLimit means the server's connection limit is full. The
	// stream waits and reconnects.
	PushKindConnectionLimit PushErrorKind = "connection_limit"
	// PushKindRateLimited means the handshake was rate limited. The stream
	// waits and reconnects.
	PushKindRateLimited PushErrorKind = "rate_limited"
	// PushKindHandshake means the handshake failed with an HTTP status that has
	// no specific meaning. Whether it is fatal follows [PushError.Fatal].
	PushKindHandshake PushErrorKind = "handshake"
	// PushKindInvalidURL means the service URL cannot be turned into a push
	// URL. Not retried.
	PushKindInvalidURL PushErrorKind = "invalid_url"
	// PushKindIdleTimeout means no frame arrived within the idle timeout. The
	// stream reconnects.
	PushKindIdleTimeout PushErrorKind = "idle_timeout"
	// PushKindClosed means the server closed the connection, for example
	// because a new connection for the same bot took over. The stream
	// reconnects.
	PushKindClosed PushErrorKind = "closed"
	// PushKindNetwork means a connection failed or dropped. The stream
	// reconnects.
	PushKindNetwork PushErrorKind = "network"
)

// PushError is an error from the push connection. It implements [SDKError].
type PushError struct {
	Kind PushErrorKind
	// Status is the HTTP status for [PushKindHandshake].
	Status int
	// Body is the truncated response body for [PushKindHandshake].
	Body string
	// Err is the underlying cause, if any.
	Err error
}

func (e *PushError) Error() string {
	switch e.Kind {
	case PushKindUnauthorized:
		return "bot token was rejected"
	case PushKindAppDisabled:
		return "the app behind this bot is disabled"
	case PushKindPushDisabled:
		return "push is not enabled on this server"
	case PushKindConnectionLimit:
		return "the server has reached its connection limit"
	case PushKindRateLimited:
		return "rate limited"
	case PushKindHandshake:
		return fmt.Sprintf("handshake rejected with http status %d", e.Status)
	case PushKindInvalidURL:
		if e.Err != nil {
			return "invalid push url: " + e.Err.Error()
		}
		return "invalid push url"
	case PushKindIdleTimeout:
		return "no data received within the idle timeout"
	case PushKindClosed:
		return "connection closed by server"
	case PushKindNetwork:
		if e.Err != nil {
			return "push network error: " + e.Err.Error()
		}
		return "push network error"
	default:
		return "push error"
	}
}

// Unwrap returns the underlying cause, if any.
func (e *PushError) Unwrap() error { return e.Err }

// Fatal reports whether reconnecting cannot help. Fatal errors end the stream
// after being returned once.
func (e *PushError) Fatal() bool {
	switch e.Kind {
	case PushKindUnauthorized, PushKindAppDisabled, PushKindPushDisabled, PushKindInvalidURL:
		return true
	case PushKindHandshake:
		return e.Status >= 400 && e.Status < 500 && e.Status != 408 && e.Status != 429
	default:
		return false
	}
}

// Retryable reports whether reconnecting may help.
func (e *PushError) Retryable() bool { return !e.Fatal() }

// Push opens a push connection. The initial handshake is synchronous and uses
// ctx; once Push returns, ctx no longer affects the stream, and [PushStream.Next]
// takes its own ctx.
//
// A failure on the first connect is returned directly. Later disconnects are
// reconnected automatically: the stream yields [ReconnectingEvent] while
// waiting and [ReconnectedEvent] on success. Only an unrecoverable error ends
// the stream, after yielding it once.
func (c *client) Push(ctx context.Context, options PushOptions) (PushStream, error) {
	target, err := newPushTarget(c.config, options)
	if err != nil {
		return nil, err
	}
	conn, connectErr := target.connect(ctx)
	if connectErr != nil {
		return nil, connectErr
	}
	streamCtx, cancel := context.WithCancel(context.Background())
	stream := &pushStream{
		target: target,
		ctx:    streamCtx,
		cancel: cancel,
		events: make(chan pushResult, pushBuffer),
		done:   make(chan struct{}),
		conn:   conn,
	}
	go stream.run(conn)
	return stream, nil
}

type pushTarget struct {
	url            string
	authorization  string
	connectTimeout time.Duration
	idleTimeout    time.Duration
	logger         *slog.Logger
	dialer         *websocket.Dialer
}

func newPushTarget(cfg Config, options PushOptions) (*pushTarget, error) {
	switch options.Filter {
	case PushFilterAll, PushFilterMessages, PushFilterEvents:
	default:
		return nil, &BuildError{Field: "filter", Reason: "must be PushFilterAll, PushFilterMessages, or PushFilterEvents"}
	}
	idleTimeout := options.IdleTimeout
	switch {
	case idleTimeout < 0:
		return nil, &BuildError{Field: "idle_timeout", Reason: "must not be negative"}
	case idleTimeout == 0:
		idleTimeout = DefaultPushIdleTimeout
	}
	wsBase, err := websocketBaseURL(cfg.BaseURL)
	if err != nil {
		return nil, err
	}
	query := url.Values{}
	switch options.Filter {
	case PushFilterMessages:
		query.Set("filter", "im")
	case PushFilterEvents:
		query.Set("filter", "event")
	}
	if options.BatchLimit != nil {
		limit := min(max(*options.BatchLimit, 1), MaxPushBatchLimit)
		query.Set("limit", fmt.Sprint(limit))
	}
	targetURL := wsBase + "/bot/ws"
	if encoded := query.Encode(); encoded != "" {
		targetURL += "?" + encoded
	}
	connectTimeout := cfg.ConnectTimeout + cfg.Timeout
	dialer := &websocket.Dialer{
		HandshakeTimeout: connectTimeout,
		Proxy:            http.ProxyFromEnvironment,
	}
	if transport, ok := cfg.HTTPClient.Transport.(*http.Transport); ok {
		if transport.Proxy != nil {
			dialer.Proxy = transport.Proxy
		}
		if transport.DialContext != nil {
			dialer.NetDialContext = transport.DialContext
		}
		if transport.TLSClientConfig != nil {
			dialer.TLSClientConfig = transport.TLSClientConfig.Clone()
		}
	}
	return &pushTarget{
		url:            targetURL,
		authorization:  cfg.Token.authorization(),
		connectTimeout: connectTimeout,
		idleTimeout:    idleTimeout,
		logger:         cfg.Logger,
		dialer:         dialer,
	}, nil
}

func websocketBaseURL(baseURL string) (string, error) {
	switch {
	case strings.HasPrefix(baseURL, "https://"):
		return "wss://" + strings.TrimPrefix(baseURL, "https://"), nil
	case strings.HasPrefix(baseURL, "http://"):
		return "ws://" + strings.TrimPrefix(baseURL, "http://"), nil
	default:
		return "", &PushError{
			Kind: PushKindInvalidURL,
			Err:  fmt.Errorf("base_url must start with http:// or https://, got `%s`", baseURL),
		}
	}
}

func (t *pushTarget) connect(parent context.Context) (*websocket.Conn, *PushError) {
	ctx, cancel := context.WithTimeout(parent, t.connectTimeout)
	defer cancel()
	header := http.Header{}
	header.Set("Authorization", t.authorization)
	header.Set("User-Agent", UserAgent)

	conn, response, err := t.dialer.DialContext(ctx, t.url, header)
	if response != nil {
		defer response.Body.Close()
	}
	if err == nil {
		return conn, nil
	}
	if response != nil && errors.Is(err, websocket.ErrBadHandshake) {
		body, _ := io.ReadAll(io.LimitReader(response.Body, bodyLimit+1))
		return nil, handshakeError(response.StatusCode, body)
	}
	if ctxErr := ctx.Err(); ctxErr != nil {
		return nil, &PushError{Kind: PushKindNetwork, Err: ctxErr}
	}
	return nil, &PushError{Kind: PushKindNetwork, Err: err}
}

func handshakeError(status int, body []byte) *PushError {
	switch status {
	case http.StatusUnauthorized:
		return &PushError{Kind: PushKindUnauthorized}
	case http.StatusForbidden:
		return &PushError{Kind: PushKindAppDisabled}
	case http.StatusTooManyRequests:
		return &PushError{Kind: PushKindRateLimited}
	}
	var envelope struct {
		Code int `json:"code"`
	}
	if err := json.Unmarshal(body, &envelope); err == nil {
		switch envelope.Code {
		case codeTokenError:
			return &PushError{Kind: PushKindUnauthorized}
		case codeAppDisabled:
			return &PushError{Kind: PushKindAppDisabled}
		case codePushMissing:
			return &PushError{Kind: PushKindPushDisabled}
		case codePushLimit:
			return &PushError{Kind: PushKindConnectionLimit}
		}
	}
	return &PushError{Kind: PushKindHandshake, Status: status, Body: truncateBody(body)}
}

func reconnectDelay(attempt uint32) time.Duration {
	shift := min(attempt-1, 6)
	base := (time.Second << shift)
	base = min(base, MaxPushReconnectDelay)
	delay := base + rand.N(base/4+1)
	return min(delay, MaxPushReconnectDelay)
}

type pushResult struct {
	event PushEvent
	err   error
}

type pushStream struct {
	target *pushTarget
	ctx    context.Context
	cancel context.CancelFunc
	events chan pushResult
	done   chan struct{}

	closeOnce sync.Once
	mu        sync.Mutex
	conn      *websocket.Conn
}

func (s *pushStream) Next(ctx context.Context) (PushEvent, error) {
	select {
	case <-s.done:
		return nil, io.EOF
	default:
	}
	select {
	case <-ctx.Done():
		return nil, ctx.Err()
	case <-s.done:
		return nil, io.EOF
	case result, ok := <-s.events:
		if !ok {
			return nil, io.EOF
		}
		return result.event, result.err
	}
}

func (s *pushStream) Close() error {
	s.closeOnce.Do(func() {
		close(s.done)
		s.cancel()
		s.mu.Lock()
		conn := s.conn
		s.mu.Unlock()
		if conn != nil {
			_ = conn.Close()
		}
	})
	return nil
}

func (s *pushStream) run(conn *websocket.Conn) {
	defer close(s.events)
	for {
		cause, reconnect := s.pump(conn)
		s.detach(conn)
		_ = conn.Close()
		if !reconnect {
			return
		}
		s.target.logger.Warn("teamgaga push connection lost", "error", cause)

		for attempt := uint32(1); ; attempt++ {
			delay := reconnectDelay(attempt)
			if !s.emit(ReconnectingEvent{Attempt: attempt, Delay: delay, Reason: cause.Error()}) {
				return
			}
			if !s.sleep(delay) {
				return
			}
			next, err := s.target.connect(s.ctx)
			if err != nil {
				if err.Fatal() {
					s.emitError(err)
					return
				}
				cause = err
				continue
			}
			conn = next
			break
		}
		if !s.attach(conn) {
			_ = conn.Close()
			return
		}
		if !s.emit(ReconnectedEvent{}) {
			_ = conn.Close()
			return
		}
	}
}

func (s *pushStream) pump(conn *websocket.Conn) (*PushError, bool) {
	idle := s.target.idleTimeout
	conn.SetPingHandler(func(data string) error {
		_ = conn.SetReadDeadline(time.Now().Add(idle))
		err := conn.WriteControl(websocket.PongMessage, []byte(data), time.Now().Add(pongTimeout))
		if errors.Is(err, websocket.ErrCloseSent) {
			return nil
		}
		return err
	})
	conn.SetPongHandler(func(string) error {
		return conn.SetReadDeadline(time.Now().Add(idle))
	})

	for {
		_ = conn.SetReadDeadline(time.Now().Add(idle))
		messageType, payload, err := conn.ReadMessage()
		if err != nil {
			if s.isClosed() {
				return nil, false
			}
			return classifyReadError(err), true
		}
		switch messageType {
		case websocket.TextMessage, websocket.BinaryMessage:
			for _, event := range parseFrame(payload) {
				if !s.emit(event) {
					return nil, false
				}
			}
		}
	}
}

func classifyReadError(err error) *PushError {
	if _, ok := errors.AsType[*websocket.CloseError](err); ok {
		return &PushError{Kind: PushKindClosed, Err: err}
	}
	if netErr, ok := errors.AsType[net.Error](err); ok && netErr.Timeout() {
		return &PushError{Kind: PushKindIdleTimeout, Err: err}
	}
	return &PushError{Kind: PushKindNetwork, Err: err}
}

func (s *pushStream) emit(event PushEvent) bool {
	select {
	case s.events <- pushResult{event: event}:
		return true
	case <-s.done:
		return false
	}
}

func (s *pushStream) emitError(err *PushError) {
	select {
	case s.events <- pushResult{err: err}:
	case <-s.done:
	}
}

func (s *pushStream) sleep(delay time.Duration) bool {
	timer := time.NewTimer(delay)
	defer timer.Stop()
	select {
	case <-timer.C:
		return true
	case <-s.done:
		return false
	}
}

func (s *pushStream) attach(conn *websocket.Conn) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	select {
	case <-s.done:
		return false
	default:
	}
	s.conn = conn
	return true
}

func (s *pushStream) detach(conn *websocket.Conn) {
	s.mu.Lock()
	if s.conn == conn {
		s.conn = nil
	}
	s.mu.Unlock()
}

func (s *pushStream) isClosed() bool {
	select {
	case <-s.done:
		return true
	default:
		return false
	}
}
