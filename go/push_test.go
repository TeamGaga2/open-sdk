package teamgaga

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/gorilla/websocket"
)

func TestParseFrame(t *testing.T) {
	attachments := `[{"filename":"a.txt","url":"https://example.com/a.txt","size":1}]`
	frame, err := json.Marshal(map[string]any{
		"im": []any{
			map[string]any{
				"message_id":   "1",
				"channel_id":   "2",
				"channel_type": 0,
				"user_id":      "3",
				"community_id": "4",
				"author": map[string]any{
					"nickname": "Alice",
					"username": "alice",
					"avatar":   "https://example.com/a.png",
					"bot":      1,
				},
				"content":     "hi",
				"nonce":       123,
				"attachments": attachments,
				"created_at":  "1700000000",
			},
		},
		"event": []any{
			map[string]any{
				"action":       "Join",
				"community_id": "4",
				"user_id":      "3",
				"created_at":   1700000001,
				"data":         map[string]any{"big": json.Number("9007199254740993")},
			},
			map[string]any{"action": "NotARealAction"},
		},
	})
	if err != nil {
		t.Fatalf("marshal frame: %v", err)
	}

	events := parseFrame(frame)
	if len(events) != 3 {
		t.Fatalf("events = %d, want 3", len(events))
	}

	message, ok := events[0].(MessageEvent)
	if !ok {
		t.Fatalf("events[0] = %T, want MessageEvent", events[0])
	}
	if message.MessageID != 1 || message.ChannelID != 2 || message.UserID != 3 {
		t.Errorf("message ids = %+v", message)
	}
	if message.CommunityID == nil || *message.CommunityID != 4 {
		t.Errorf("community = %v", message.CommunityID)
	}
	if message.Content == nil || *message.Content != "hi" {
		t.Errorf("content = %v", message.Content)
	}
	if message.Nonce == nil || *message.Nonce != 123 {
		t.Errorf("nonce = %v", message.Nonce)
	}
	if message.CreatedAt == nil || *message.CreatedAt != "1700000000" {
		t.Errorf("created at = %v", message.CreatedAt)
	}
	if message.Author == nil || message.Author.IsBot == nil || !*message.Author.IsBot {
		t.Errorf("author = %+v", message.Author)
	}
	parsedAttachments, err := message.Attachments()
	if err != nil {
		t.Fatalf("attachments: %v", err)
	}
	if len(parsedAttachments) != 1 || parsedAttachments[0].Filename != "a.txt" {
		t.Errorf("attachments = %+v", parsedAttachments)
	}
	if MessageEvent(message).EventKind() != EventKindMessage {
		t.Errorf("kind = %s", message.EventKind())
	}

	join, ok := events[1].(MemberJoinEvent)
	if !ok {
		t.Fatalf("events[1] = %T, want MemberJoinEvent", events[1])
	}
	if join.CreatedAt == nil || *join.CreatedAt != 1700000001 {
		t.Errorf("created at = %v", join.CreatedAt)
	}
	var data map[string]any
	if err := join.DecodeData(&data); err != nil {
		t.Fatalf("DecodeData: %v", err)
	}
	number, ok := data["big"].(json.Number)
	if !ok || number.String() != "9007199254740993" {
		t.Errorf("data = %#v", data)
	}

	unknown, ok := events[2].(UnknownEvent)
	if !ok || unknown.Action != "NotARealAction" {
		t.Errorf("events[2] = %#v", events[2])
	}
}

func TestParseFrameUnknownInputs(t *testing.T) {
	events := parseFrame([]byte(`{"im":[{"message_id":"1"}],"event":[]}`))
	if len(events) != 1 {
		t.Fatalf("events = %#v", events)
	}
	unknown, ok := events[0].(UnknownEvent)
	if !ok || unknown.Action != "im" || !strings.Contains(unknown.RawJSON, "message_id") {
		t.Errorf("event = %#v", events[0])
	}

	for _, input := range []string{`null`, `[]`, `"text"`, `{`, ``} {
		events = parseFrame([]byte(input))
		if len(events) != 1 {
			t.Errorf("parseFrame(%q) = %#v", input, events)
			continue
		}
		unknown, ok := events[0].(UnknownEvent)
		if !ok || unknown.Action != "frame" {
			t.Errorf("parseFrame(%q) = %#v", input, events[0])
		}
	}
}

func TestMessageEventAttachments(t *testing.T) {
	message := MessageEvent{}
	attachments, err := message.Attachments()
	if err != nil || attachments != nil {
		t.Fatalf("attachments = %v, %v", attachments, err)
	}
	empty := ""
	message.AttachmentsJSON = &empty
	attachments, err = message.Attachments()
	if err != nil || attachments != nil {
		t.Fatalf("empty attachments = %v, %v", attachments, err)
	}
	bad := "["
	message.AttachmentsJSON = &bad
	if _, err := message.Attachments(); err == nil {
		t.Error("expected malformed attachments to fail")
	}
}

func TestHandshakeErrorMapping(t *testing.T) {
	tests := []struct {
		status int
		body   string
		kind   PushErrorKind
		fatal  bool
	}{
		{http.StatusUnauthorized, "", PushKindUnauthorized, true},
		{http.StatusForbidden, `{"status":false,"code":1002}`, PushKindAppDisabled, true},
		{http.StatusTooManyRequests, "", PushKindRateLimited, false},
		{http.StatusOK, `{"status":false,"code":1103,"message":""}`, PushKindUnauthorized, true},
		{http.StatusOK, `{"status":false,"code":4003}`, PushKindAppDisabled, true},
		{http.StatusOK, `{"status":false,"code":1002,"message":""}`, PushKindPushDisabled, true},
		{http.StatusOK, `{"status":false,"code":4301}`, PushKindConnectionLimit, false},
		{http.StatusMethodNotAllowed, "CONNECT only", PushKindHandshake, true},
		{http.StatusBadGateway, "bad gateway", PushKindHandshake, false},
	}
	for _, test := range tests {
		err := handshakeError(test.status, []byte(test.body))
		if err.Kind != test.kind {
			t.Errorf("status %d: kind = %q, want %q", test.status, err.Kind, test.kind)
		}
		if err.Fatal() != test.fatal {
			t.Errorf("status %d: fatal = %v, want %v", test.status, err.Fatal(), test.fatal)
		}
		if err.Retryable() == test.fatal {
			t.Errorf("status %d: retryable should be the inverse of fatal", test.status)
		}
		if err.Kind == PushKindHandshake && err.Status != test.status {
			t.Errorf("status %d: recorded status = %d", test.status, err.Status)
		}
	}
}

func TestReconnectDelay(t *testing.T) {
	for attempt, base := range map[uint32]time.Duration{1: time.Second, 2: 2 * time.Second, 3: 4 * time.Second} {
		delay := reconnectDelay(attempt)
		if delay < base || delay > base+base/4 {
			t.Errorf("attempt %d: delay = %s, want within [%s, %s]", attempt, delay, base, base+base/4)
		}
	}
	if delay := reconnectDelay(20); delay != MaxPushReconnectDelay {
		t.Errorf("attempt 20: delay = %s, want %s", delay, MaxPushReconnectDelay)
	}
}

func TestWebsocketBaseURL(t *testing.T) {
	tests := map[string]string{
		"https://example.com/api": "wss://example.com/api",
		"http://localhost:8080":   "ws://localhost:8080",
	}
	for input, want := range tests {
		got, err := websocketBaseURL(input)
		if err != nil || got != want {
			t.Errorf("websocketBaseURL(%q) = %q, %v", input, got, err)
		}
	}
	_, err := websocketBaseURL("ftp://example.com")
	var pushErr *PushError
	if !errors.As(err, &pushErr) || pushErr.Kind != PushKindInvalidURL || !pushErr.Fatal() {
		t.Fatalf("error = %#v", err)
	}
}

func TestPushHandshakeFailure(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(http.StatusUnauthorized)
		_, _ = w.Write([]byte("denied"))
	})
	_, err := client.Push(context.Background(), PushOptions{})
	var pushErr *PushError
	if !errors.As(err, &pushErr) || pushErr.Kind != PushKindUnauthorized {
		t.Fatalf("error = %#v", err)
	}
}

func TestPushFilterQuery(t *testing.T) {
	upgrader := websocket.Upgrader{}
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/api/bot/ws" {
			t.Errorf("path = %s", r.URL.Path)
		}
		if got := r.URL.Query().Get("filter"); got != "im" {
			t.Errorf("filter = %q", got)
		}
		if got := r.URL.Query().Get("limit"); got != "5" {
			t.Errorf("limit = %q", got)
		}
		if got := r.Header.Get("Authorization"); got != "Bot "+testToken {
			t.Errorf("Authorization = %q", got)
		}
		conn, err := upgrader.Upgrade(w, r, nil)
		if err != nil {
			t.Errorf("upgrade: %v", err)
			return
		}
		_ = conn.Close()
	})
	limit := uint32(5)
	stream, err := client.Push(context.Background(), PushOptions{
		Filter:     PushFilterMessages,
		BatchLimit: &limit,
	})
	if err != nil {
		t.Fatalf("Push: %v", err)
	}
	stream.Close()
}

func TestPushReceivesEvents(t *testing.T) {
	upgrader := websocket.Upgrader{}
	frame, err := json.Marshal(map[string]any{
		"im": []any{map[string]any{
			"message_id":   "1",
			"channel_id":   "2",
			"channel_type": 0,
			"user_id":      "3",
			"content":      "hello",
		}},
		"event": []any{map[string]any{"action": "Join", "user_id": "3"}},
	})
	if err != nil {
		t.Fatalf("marshal frame: %v", err)
	}
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		conn, err := upgrader.Upgrade(w, r, nil)
		if err != nil {
			t.Errorf("upgrade: %v", err)
			return
		}
		defer conn.Close()
		if err := conn.WriteMessage(websocket.TextMessage, frame); err != nil {
			return
		}
		for {
			if _, _, err := conn.ReadMessage(); err != nil {
				return
			}
		}
	})
	stream, err := client.Push(context.Background(), PushOptions{})
	if err != nil {
		t.Fatalf("Push: %v", err)
	}
	defer stream.Close()

	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	event, err := stream.Next(ctx)
	if err != nil {
		t.Fatalf("Next: %v", err)
	}
	message, ok := event.(MessageEvent)
	if !ok || message.Content == nil || *message.Content != "hello" {
		t.Fatalf("event = %#v", event)
	}
	event, err = stream.Next(ctx)
	if err != nil {
		t.Fatalf("Next: %v", err)
	}
	if _, ok := event.(MemberJoinEvent); !ok {
		t.Fatalf("event = %T, want MemberJoinEvent", event)
	}

	stream.Close()
	if _, err := stream.Next(ctx); !errors.Is(err, io.EOF) {
		t.Fatalf("after Close: %v", err)
	}
}

func TestPushReconnects(t *testing.T) {
	upgrader := websocket.Upgrader{}
	var connections atomic.Int32
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		conn, err := upgrader.Upgrade(w, r, nil)
		if err != nil {
			t.Errorf("upgrade: %v", err)
			return
		}
		defer conn.Close()
		if connections.Add(1) == 1 {
			return
		}
		frame := []byte(`{"im":[{"message_id":"1","channel_id":"2","channel_type":0,"user_id":"3","content":"back"}]}`)
		if err := conn.WriteMessage(websocket.TextMessage, frame); err != nil {
			return
		}
		for {
			if _, _, err := conn.ReadMessage(); err != nil {
				return
			}
		}
	})
	stream, err := client.Push(context.Background(), PushOptions{})
	if err != nil {
		t.Fatalf("Push: %v", err)
	}
	defer stream.Close()

	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	event, err := stream.Next(ctx)
	if err != nil {
		t.Fatalf("Next: %v", err)
	}
	reconnecting, ok := event.(ReconnectingEvent)
	if !ok {
		t.Fatalf("event = %T, want ReconnectingEvent", event)
	}
	if reconnecting.Attempt != 1 || reconnecting.Delay < time.Second || reconnecting.Reason == "" {
		t.Errorf("reconnecting = %+v", reconnecting)
	}

	event, err = stream.Next(ctx)
	if err != nil {
		t.Fatalf("Next: %v", err)
	}
	if _, ok := event.(ReconnectedEvent); !ok {
		t.Fatalf("event = %T, want ReconnectedEvent", event)
	}

	event, err = stream.Next(ctx)
	if err != nil {
		t.Fatalf("Next: %v", err)
	}
	message, ok := event.(MessageEvent)
	if !ok || message.Content == nil || *message.Content != "back" {
		t.Fatalf("event = %#v", event)
	}
}

func TestPushIdleTimeout(t *testing.T) {
	upgrader := websocket.Upgrader{}
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		conn, err := upgrader.Upgrade(w, r, nil)
		if err != nil {
			return
		}
		defer conn.Close()
		for {
			if _, _, err := conn.ReadMessage(); err != nil {
				return
			}
		}
	})
	stream, err := client.Push(context.Background(), PushOptions{IdleTimeout: 100 * time.Millisecond})
	if err != nil {
		t.Fatalf("Push: %v", err)
	}
	defer stream.Close()

	ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
	defer cancel()
	event, err := stream.Next(ctx)
	if err != nil {
		t.Fatalf("Next: %v", err)
	}
	reconnecting, ok := event.(ReconnectingEvent)
	if !ok {
		t.Fatalf("event = %T, want ReconnectingEvent", event)
	}
	if !strings.Contains(reconnecting.Reason, "idle") {
		t.Errorf("reason = %q", reconnecting.Reason)
	}
}

func TestPushNextContext(t *testing.T) {
	upgrader := websocket.Upgrader{}
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		conn, err := upgrader.Upgrade(w, r, nil)
		if err != nil {
			return
		}
		defer conn.Close()
		for {
			if _, _, err := conn.ReadMessage(); err != nil {
				return
			}
		}
	})
	stream, err := client.Push(context.Background(), PushOptions{})
	if err != nil {
		t.Fatalf("Push: %v", err)
	}
	defer stream.Close()

	ctx, cancel := context.WithTimeout(context.Background(), 50*time.Millisecond)
	defer cancel()
	if _, err := stream.Next(ctx); !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("Next error = %v, want deadline exceeded", err)
	}
	// A canceled Next must not close the stream.
	stream.Close()
}

func TestPushRejectsBadOptions(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		t.Error("the request should not be sent")
	})
	_, err := client.Push(context.Background(), PushOptions{Filter: PushFilter(42)})
	var buildErr *BuildError
	if !errors.As(err, &buildErr) || buildErr.Field != "filter" {
		t.Fatalf("error = %#v", err)
	}
	_, err = client.Push(context.Background(), PushOptions{IdleTimeout: -time.Second})
	if !errors.As(err, &buildErr) || buildErr.Field != "idle_timeout" {
		t.Fatalf("error = %#v", err)
	}
}
