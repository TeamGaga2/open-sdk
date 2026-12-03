package teamgaga

import (
	"bytes"
	"encoding/json"
	"fmt"
	"time"
)

// EventKind identifies the concrete type of a [PushEvent].
type EventKind string

const (
	EventKindMessage           EventKind = "message"
	EventKindReaction          EventKind = "reaction"
	EventKindMemberJoin        EventKind = "member_join"
	EventKindMemberLeave       EventKind = "member_leave"
	EventKindMessageDelete     EventKind = "message_delete"
	EventKindInteractionCreate EventKind = "interaction_create"
	EventKindCallback          EventKind = "callback"
	EventKindUnknown           EventKind = "unknown"
	EventKindReconnecting      EventKind = "reconnecting"
	EventKindReconnected       EventKind = "reconnected"
)

// PushEvent is one item from the push connection: a message, an event, or a
// connection-state change. New kinds may be added later; keep a default branch
// in type switches.
type PushEvent interface {
	EventKind() EventKind
}

// Author is the profile of a message sender.
type Author struct {
	Nickname *string
	Username *string
	Avatar   *string
	IsBot    *bool
}

// UnmarshalJSON accepts the server's bool or numeric flag.
func (a *Author) UnmarshalJSON(data []byte) error {
	var w struct {
		Nickname *string         `json:"nickname"`
		Username *string         `json:"username"`
		Avatar   *string         `json:"avatar"`
		Bot      json.RawMessage `json:"bot"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	isBot, err := optionalFlexBool(w.Bot)
	if err != nil {
		return fmt.Errorf("field `bot`: %w", err)
	}
	*a = Author{
		Nickname: w.Nickname,
		Username: w.Username,
		Avatar:   w.Avatar,
		IsBot:    isBot,
	}
	return nil
}

// MessageEvent is a message a user sent in a channel.
//
// In a community channel, only messages that mention the bot are pushed by
// default. Messages the bot sends itself are not pushed.
type MessageEvent struct {
	MessageID   MessageID
	ChannelID   ChannelID
	ChannelType ChannelType
	UserID      UserID
	CommunityID *CommunityID
	Author      *Author
	Content     *string
	Nonce       *int64
	// AttachmentsJSON is the raw JSON string of the attachments. Parse it with
	// [MessageEvent.Attachments].
	AttachmentsJSON *string
	// CreatedAt is the time the message was sent. The server sends it as a
	// string.
	CreatedAt *string
}

// EventKind implements [PushEvent].
func (MessageEvent) EventKind() EventKind { return EventKindMessage }

// Attachments parses the attachments. It returns nil when there are none and an
// error when the JSON is malformed.
func (m MessageEvent) Attachments() ([]Attachment, error) {
	if m.AttachmentsJSON == nil {
		return nil, nil
	}
	raw := bytes.TrimSpace([]byte(*m.AttachmentsJSON))
	if len(raw) == 0 || bytes.Equal(raw, []byte("null")) {
		return nil, nil
	}
	var attachments []Attachment
	if err := json.Unmarshal(raw, &attachments); err != nil {
		return nil, fmt.Errorf("invalid attachments: %w", err)
	}
	return attachments, nil
}

// EventPayload holds the fields shared by events, plus the payload they carry.
type EventPayload struct {
	CommunityID *CommunityID
	ChannelID   *ChannelID
	UserID      *UserID
	MessageID   *MessageID
	// CreatedAt is the event time (Unix seconds).
	CreatedAt *int64
	// Data is the event-specific payload. Use [EventPayload.DecodeData] to
	// decode it without losing integer precision.
	Data json.RawMessage
}

// DecodeData decodes Data into dst with json.Number preserved, so large
// integers are not rounded.
func (p EventPayload) DecodeData(dst any) error {
	if isEmptyData(p.Data) {
		return nil
	}
	decoder := json.NewDecoder(bytes.NewReader(p.Data))
	decoder.UseNumber()
	return decoder.Decode(dst)
}

// ReactionEvent is a reaction. It is pushed only when a user reacts to a
// message the bot itself sent. Data contains name and enable.
type ReactionEvent struct{ EventPayload }

// EventKind implements [PushEvent].
func (ReactionEvent) EventKind() EventKind { return EventKindReaction }

// MemberJoinEvent means a member joined the community.
type MemberJoinEvent struct{ EventPayload }

// EventKind implements [PushEvent].
func (MemberJoinEvent) EventKind() EventKind { return EventKindMemberJoin }

// MemberLeaveEvent means a member left the community or was removed.
type MemberLeaveEvent struct{ EventPayload }

// EventKind implements [PushEvent].
func (MemberLeaveEvent) EventKind() EventKind { return EventKindMemberLeave }

// MessageDeleteEvent means a message was deleted.
type MessageDeleteEvent struct{ EventPayload }

// EventKind implements [PushEvent].
func (MessageDeleteEvent) EventKind() EventKind { return EventKindMessageDelete }

// InteractionCreateEvent means a user ran a slash command.
type InteractionCreateEvent struct{ EventPayload }

// EventKind implements [PushEvent].
func (InteractionCreateEvent) EventKind() EventKind { return EventKindInteractionCreate }

// CallbackEvent is a user callback.
type CallbackEvent struct{ EventPayload }

// EventKind implements [PushEvent].
func (CallbackEvent) EventKind() EventKind { return EventKindCallback }

// UnknownEvent is content the SDK does not recognize, passed through as-is.
//
// The server rewrites event names it does not recognize to "Unknown", so Action
// often does not contain the original name. The event data is only in RawJSON.
type UnknownEvent struct {
	// Action is the event name. An unparseable message uses "im"; an
	// unparseable frame uses "frame".
	Action string
	// RawJSON is the compact raw JSON.
	RawJSON string
}

// EventKind implements [PushEvent].
func (UnknownEvent) EventKind() EventKind { return EventKindUnknown }

// ReconnectingEvent means the connection dropped and will reconnect for the
// given attempt after the given delay. Content produced while disconnected
// stays in the platform queue and is delivered after reconnect.
type ReconnectingEvent struct {
	// Attempt starts at 1.
	Attempt uint32
	// Delay is the intended wait before the reconnect attempt.
	Delay time.Duration
	// Reason is why the connection dropped, or why the previous reconnect
	// failed.
	Reason string
}

// EventKind implements [PushEvent].
func (ReconnectingEvent) EventKind() EventKind { return EventKindReconnecting }

// ReconnectedEvent means reconnecting succeeded.
type ReconnectedEvent struct{}

// EventKind implements [PushEvent].
func (ReconnectedEvent) EventKind() EventKind { return EventKindReconnected }

func parseFrame(text []byte) []PushEvent {
	trimmed := bytes.TrimSpace(text)
	if len(trimmed) == 0 || trimmed[0] != '{' {
		return []PushEvent{UnknownEvent{Action: "frame", RawJSON: string(text)}}
	}
	var frame struct {
		IM    []json.RawMessage `json:"im"`
		Event []json.RawMessage `json:"event"`
	}
	if err := json.Unmarshal(trimmed, &frame); err != nil {
		return []PushEvent{UnknownEvent{Action: "frame", RawJSON: string(text)}}
	}
	items := make([]PushEvent, 0, len(frame.IM)+len(frame.Event))
	for _, raw := range frame.IM {
		message, err := parseMessageEvent(raw)
		if err != nil {
			items = append(items, UnknownEvent{Action: "im", RawJSON: compactJSON(raw)})
			continue
		}
		items = append(items, message)
	}
	for _, raw := range frame.Event {
		items = append(items, parseEvent(raw))
	}
	return items
}

func parseMessageEvent(raw json.RawMessage) (MessageEvent, error) {
	var w struct {
		MessageID   *MessageID      `json:"message_id"`
		ChannelID   *ChannelID      `json:"channel_id"`
		ChannelType *ChannelType    `json:"channel_type"`
		UserID      *UserID         `json:"user_id"`
		CommunityID *CommunityID    `json:"community_id"`
		Author      json.RawMessage `json:"author"`
		Content     *string         `json:"content"`
		Nonce       json.RawMessage `json:"nonce"`
		Attachments json.RawMessage `json:"attachments"`
		CreatedAt   json.RawMessage `json:"created_at"`
	}
	if err := json.Unmarshal(raw, &w); err != nil {
		return MessageEvent{}, err
	}
	messageID, err := requiredField(w.MessageID, "message_id")
	if err != nil {
		return MessageEvent{}, err
	}
	channelID, err := requiredField(w.ChannelID, "channel_id")
	if err != nil {
		return MessageEvent{}, err
	}
	channelType, err := requiredField(w.ChannelType, "channel_type")
	if err != nil {
		return MessageEvent{}, err
	}
	userID, err := requiredField(w.UserID, "user_id")
	if err != nil {
		return MessageEvent{}, err
	}
	nonce, err := optionalFlexInt64(w.Nonce)
	if err != nil {
		return MessageEvent{}, fmt.Errorf("field `nonce`: %w", err)
	}
	attachments, err := optionalRawString(w.Attachments)
	if err != nil {
		return MessageEvent{}, fmt.Errorf("field `attachments`: %w", err)
	}
	createdAt, err := optionalStringOrNumber(w.CreatedAt)
	if err != nil {
		return MessageEvent{}, fmt.Errorf("field `created_at`: %w", err)
	}
	var author *Author
	if !isEmptyData(w.Author) {
		var value Author
		if err := json.Unmarshal(w.Author, &value); err != nil {
			return MessageEvent{}, fmt.Errorf("field `author`: %w", err)
		}
		author = &value
	}
	return MessageEvent{
		MessageID:       messageID,
		ChannelID:       channelID,
		ChannelType:     channelType,
		UserID:          userID,
		CommunityID:     w.CommunityID,
		Author:          author,
		Content:         w.Content,
		Nonce:           nonce,
		AttachmentsJSON: attachments,
		CreatedAt:       createdAt,
	}, nil
}

func parseEvent(raw json.RawMessage) PushEvent {
	trimmed := bytes.TrimSpace(raw)
	if len(trimmed) == 0 || trimmed[0] != '{' {
		return UnknownEvent{Action: "", RawJSON: compactJSON(raw)}
	}
	var head struct {
		Action json.RawMessage `json:"action"`
	}
	if err := json.Unmarshal(trimmed, &head); err != nil {
		return UnknownEvent{Action: "", RawJSON: compactJSON(raw)}
	}
	action := ""
	if !isEmptyData(head.Action) {
		if err := json.Unmarshal(head.Action, &action); err != nil {
			return UnknownEvent{Action: "", RawJSON: compactJSON(raw)}
		}
	}
	payload, err := parseEventPayload(trimmed)
	if err != nil {
		return UnknownEvent{Action: action, RawJSON: compactJSON(raw)}
	}
	switch action {
	case "Reaction":
		return ReactionEvent{EventPayload: payload}
	case "Join":
		return MemberJoinEvent{EventPayload: payload}
	case "Leave":
		return MemberLeaveEvent{EventPayload: payload}
	case "DeleteMessage":
		return MessageDeleteEvent{EventPayload: payload}
	case "InteractionCreate":
		return InteractionCreateEvent{EventPayload: payload}
	case "Callback":
		return CallbackEvent{EventPayload: payload}
	default:
		return UnknownEvent{Action: action, RawJSON: compactJSON(raw)}
	}
}

func parseEventPayload(raw json.RawMessage) (EventPayload, error) {
	var w struct {
		CommunityID *CommunityID    `json:"community_id"`
		ChannelID   *ChannelID      `json:"channel_id"`
		UserID      *UserID         `json:"user_id"`
		MessageID   *MessageID      `json:"message_id"`
		CreatedAt   json.RawMessage `json:"created_at"`
		Data        json.RawMessage `json:"data"`
	}
	if err := json.Unmarshal(raw, &w); err != nil {
		return EventPayload{}, err
	}
	createdAt, err := optionalFlexInt64(w.CreatedAt)
	if err != nil {
		return EventPayload{}, fmt.Errorf("field `created_at`: %w", err)
	}
	return EventPayload{
		CommunityID: w.CommunityID,
		ChannelID:   w.ChannelID,
		UserID:      w.UserID,
		MessageID:   w.MessageID,
		CreatedAt:   createdAt,
		Data:        w.Data,
	}, nil
}

func optionalRawString(raw json.RawMessage) (*string, error) {
	if isEmptyData(raw) {
		return nil, nil
	}
	if bytes.Equal(bytes.TrimSpace(raw), []byte(`""`)) {
		value := ""
		return &value, nil
	}
	var value string
	if err := json.Unmarshal(raw, &value); err != nil {
		return nil, err
	}
	return &value, nil
}

func compactJSON(raw []byte) string {
	trimmed := bytes.TrimSpace(raw)
	if len(trimmed) == 0 {
		return ""
	}
	var buf bytes.Buffer
	if err := json.Compact(&buf, trimmed); err != nil {
		return string(trimmed)
	}
	return buf.String()
}
