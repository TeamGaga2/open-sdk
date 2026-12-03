package teamgaga

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"strings"
	"testing"
)

func TestSendMessage(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost || r.URL.Path != "/api/bot/v1/messages" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		body := decodeBody(t, r)
		if body["channel_id"] != "10" || body["content"] != "hello" {
			t.Errorf("body = %#v", body)
		}
		attachments, ok := body["attachments"].([]any)
		if !ok || len(attachments) != 1 {
			t.Errorf("attachments = %#v", body["attachments"])
		}
		if body["ephemeral"] != true {
			t.Errorf("ephemeral = %v", body["ephemeral"])
		}
		if users, ok := body["user_ids"].([]any); !ok || len(users) != 2 || users[0] != "1" {
			t.Errorf("user_ids = %#v", body["user_ids"])
		}
		if body["disable_reactions"] != false {
			t.Errorf("disable_reactions = %v", body["disable_reactions"])
		}
		if reactions, ok := body["reactions"].([]any); !ok || len(reactions) != 1 {
			t.Errorf("reactions = %#v", body["reactions"])
		}
		if body["quote_id"] != "9" || body["nonce"] != "123" {
			t.Errorf("quote/nonce = %v/%v", body["quote_id"], body["nonce"])
		}
		writeSuccess(t, w, map[string]any{"message_id": "777"})
	})
	allow := true
	quote := MessageID(9)
	nonce := int64(123)
	message, err := client.SendMessage(context.Background(), SendMessageParams{
		ChannelID:          10,
		Content:            "hello",
		Attachments:        []Attachment{NewAttachment("a.txt", "https://example.com/a.txt", 1)},
		EphemeralTo:        []UserID{1, 2},
		AllowUserReactions: &allow,
		Reactions:          []string{"ok"},
		QuoteID:            &quote,
		Nonce:              &nonce,
	})
	if err != nil {
		t.Fatalf("SendMessage: %v", err)
	}
	if message.MessageID != 777 {
		t.Errorf("message = %+v", message)
	}
}

func TestSendMessageAttachmentOnlyIsAllowed(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		body := decodeBody(t, r)
		if body["content"] != "" {
			t.Errorf("content = %v", body["content"])
		}
		writeSuccess(t, w, map[string]any{"message_id": "1"})
	})
	_, err := client.SendMessage(context.Background(), SendMessageParams{
		ChannelID:   1,
		Attachments: []Attachment{NewAttachment("a.txt", "https://example.com/a.txt", 1)},
	})
	if err != nil {
		t.Fatalf("SendMessage: %v", err)
	}
}

func TestSendMessageRejectsEmptyEphemeral(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		t.Error("the request should not be sent")
	})
	_, err := client.SendMessage(context.Background(), SendMessageParams{
		ChannelID:   1,
		Content:     "x",
		EphemeralTo: []UserID{},
	})
	var buildErr *BuildError
	if !errors.As(err, &buildErr) || buildErr.Field != "ephemeral_to" {
		t.Fatalf("error = %#v", err)
	}
}

func TestSendMessageMissingID(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		writeSuccess(t, w, map[string]any{})
	})
	_, err := client.SendMessage(context.Background(), SendMessageParams{ChannelID: 1, Content: "x"})
	var decodeErr *DecodeError
	if !errors.As(err, &decodeErr) {
		t.Fatalf("error = %T, want *DecodeError", err)
	}
}

func TestSendMessageZeroIDIsNotDelivered(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		writeSuccess(t, w, map[string]any{"message_id": "0"})
	})
	_, err := client.SendMessage(context.Background(), SendMessageParams{ChannelID: 1, Content: "x"})
	var serviceErr *ServiceError
	if !errors.As(err, &serviceErr) || serviceErr.Kind != ServiceKindNotDelivered || serviceErr.Code != nil {
		t.Fatalf("error = %#v", err)
	}
}

func TestSendMarkdownMessage(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/api/bot/v1/md_messages" {
			t.Errorf("path = %s", r.URL.Path)
		}
		body := decodeBody(t, r)
		if body["channel_id"] != "5" || body["title"] != "Release" || body["content"] != "**done**" {
			t.Errorf("body = %#v", body)
		}
		if body["ephemeral"] != true || body["user_ids"].([]any)[0] != "7" {
			t.Errorf("ephemeral body = %#v", body)
		}
		writeSuccess(t, w, map[string]any{"message_id": "20"})
	})
	title := "Release"
	message, err := client.SendMarkdownMessage(context.Background(), SendMarkdownMessageParams{
		ChannelID:   5,
		Content:     "**done**",
		Title:       &title,
		EphemeralTo: []UserID{7},
	})
	if err != nil {
		t.Fatalf("SendMarkdownMessage: %v", err)
	}
	if message.MessageID != 20 {
		t.Errorf("message = %+v", message)
	}
}

func TestSendMarkdownMessageRejectsLongContent(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		t.Error("the request should not be sent")
	})
	_, err := client.SendMarkdownMessage(context.Background(), SendMarkdownMessageParams{
		ChannelID: 1,
		Content:   strings.Repeat("a", MaxMarkdownChars+1),
	})
	var buildErr *BuildError
	if !errors.As(err, &buildErr) || buildErr.Field != "content" {
		t.Fatalf("error = %#v", err)
	}
}

func TestBatchSendMessage(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/api/bot/v1/messages/batch" {
			t.Errorf("path = %s", r.URL.Path)
		}
		body := decodeBody(t, r)
		items, ok := body["items"].([]any)
		if !ok || len(items) != 1 {
			t.Fatalf("items = %#v", body["items"])
		}
		item := items[0].(map[string]any)
		channels := item["channel_ids"].([]any)
		if len(channels) != 2 || channels[0] != "1" || channels[1] != "2" {
			t.Errorf("channel_ids = %#v", channels)
		}
		writeSuccess(t, w, []string{"2"})
	})
	result, err := client.BatchSendMessage(context.Background(), BatchSendMessageParams{
		ChannelIDs: []ChannelID{1, 2},
		Content:    "hi",
	})
	if err != nil {
		t.Fatalf("BatchSendMessage: %v", err)
	}
	if len(result.FailedChannelIDs) != 1 || result.FailedChannelIDs[0] != 2 {
		t.Errorf("result = %+v", result)
	}
}

func TestBatchSendMessageNoFailures(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		writeSuccess(t, w, nil)
	})
	result, err := client.BatchSendMessage(context.Background(), BatchSendMessageParams{
		ChannelIDs: []ChannelID{1},
		Content:    "hi",
	})
	if err != nil {
		t.Fatalf("BatchSendMessage: %v", err)
	}
	if result.FailedChannelIDs == nil || len(result.FailedChannelIDs) != 0 {
		t.Errorf("failed channels = %#v", result.FailedChannelIDs)
	}
}

func TestGetMessage(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/api/bot/v1/channels/10/messages/20" {
			t.Errorf("path = %s", r.URL.Path)
		}
		writeSuccess(t, w, map[string]any{
			"message_id":   "20",
			"channel_id":   "10",
			"community_id": "1",
			"author_id":    "7",
			"type":         7,
			"content":      "hello",
			"is_updated":   true,
		})
	})
	message, err := client.GetMessage(context.Background(), GetMessageParams{ChannelID: 10, MessageID: 20})
	if err != nil {
		t.Fatalf("GetMessage: %v", err)
	}
	if message.MessageID != 20 || message.MessageType != MessageTypeRichText || !message.IsUpdated {
		t.Errorf("message = %+v", message)
	}
	if message.CommunityID == nil || *message.CommunityID != 1 {
		t.Errorf("community = %v", message.CommunityID)
	}
}

func TestGetMessageServiceError(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		writeEnvelope(w, http.StatusOK, 2403, "gone")
	})
	_, err := client.GetMessage(context.Background(), GetMessageParams{ChannelID: 10, MessageID: 20})
	var serviceErr *ServiceError
	if !errors.As(err, &serviceErr) {
		t.Fatalf("error = %T, want *ServiceError", err)
	}
	if serviceErr.Operation != "get_message" || serviceErr.Kind != ServiceKindUnhandled {
		t.Errorf("service error = %+v", serviceErr)
	}
	if serviceErr.Code == nil || *serviceErr.Code != 2403 {
		t.Errorf("code = %v", serviceErr.Code)
	}
}

func TestEditMessageAttachments(t *testing.T) {
	var seen []map[string]any
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPatch || r.URL.Path != "/api/bot/v1/messages/20" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		seen = append(seen, decodeBody(t, r))
		writeSuccess(t, w, nil)
	})
	params := EditMessageParams{ChannelID: 10, MessageID: 20, Content: "new"}
	if err := client.EditMessage(context.Background(), params); err != nil {
		t.Fatalf("EditMessage: %v", err)
	}
	params.Attachments = []Attachment{}
	if err := client.EditMessage(context.Background(), params); err != nil {
		t.Fatalf("EditMessage with empty attachments: %v", err)
	}
	if len(seen) != 2 {
		t.Fatalf("requests = %d", len(seen))
	}
	if _, ok := seen[0]["attachments"]; ok {
		t.Errorf("nil attachments should be omitted: %#v", seen[0])
	}
	if _, ok := seen[1]["attachments"]; !ok {
		t.Errorf("empty attachments should be sent to clear them: %#v", seen[1])
	}
}

func TestSetReactionDefault(t *testing.T) {
	var bodies []map[string]any
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPatch || r.URL.Path != "/api/bot/v1/channels/1/messages/2/reaction" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		bodies = append(bodies, decodeBody(t, r))
		writeSuccess(t, w, nil)
	})
	base := SetReactionParams{ChannelID: 1, MessageID: 2, Name: "ok"}
	if err := client.SetReaction(context.Background(), base); err != nil {
		t.Fatalf("SetReaction: %v", err)
	}
	disabled := false
	base.Enabled = &disabled
	if err := client.SetReaction(context.Background(), base); err != nil {
		t.Fatalf("SetReaction: %v", err)
	}
	if bodies[0]["enable"] != true || bodies[1]["enable"] != false {
		t.Errorf("bodies = %#v", bodies)
	}
}

func TestRetractMessage(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodDelete || r.URL.Path != "/api/bot/v1/channels/1/messages/2" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		writeSuccess(t, w, nil)
	})
	if err := client.RetractMessage(context.Background(), RetractMessageParams{ChannelID: 1, MessageID: 2}); err != nil {
		t.Fatalf("RetractMessage: %v", err)
	}
}

func TestSetMessageSlots(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/api/bot/v1/messages/keys" {
			t.Errorf("path = %s", r.URL.Path)
		}
		body := decodeBody(t, r)
		if body["member_id"] != "7" || body["message_id"] != "2" || body["channel_id"] != "1" {
			t.Errorf("body = %#v", body)
		}
		if slots, ok := body["keys"].([]any); !ok || len(slots) != 2 || slots[0] != "count_1" {
			t.Errorf("keys = %#v", body["keys"])
		}
		writeSuccess(t, w, nil)
	})
	err := client.SetMessageSlots(context.Background(), SetMessageSlotsParams{
		ChannelID: 1,
		MessageID: 2,
		MemberID:  7,
		Slots:     []string{"count_1", "user_2"},
	})
	if err != nil {
		t.Fatalf("SetMessageSlots: %v", err)
	}

	for _, slot := range []string{"count", "count_", "_1", "count_1x", "count_-1", "count_99999999999"} {
		err := client.SetMessageSlots(context.Background(), SetMessageSlotsParams{
			ChannelID: 1,
			MessageID: 2,
			MemberID:  7,
			Slots:     []string{slot},
		})
		var buildErr *BuildError
		if !errors.As(err, &buildErr) || buildErr.Field != "slot" {
			t.Errorf("slot %q: error = %#v", slot, err)
		}
	}
}

func TestMessageIDStringInJSON(t *testing.T) {
	encoded, err := json.Marshal(SentMessage{MessageID: 9007199254740993})
	if err != nil {
		t.Fatalf("marshal: %v", err)
	}
	if string(encoded) != `{"MessageID":"9007199254740993"}` {
		t.Errorf("encoded = %s", encoded)
	}
}
