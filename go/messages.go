package teamgaga

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"strconv"
	"strings"
)

// SendMessageParams sends a normal message.
type SendMessageParams struct {
	ChannelID ChannelID
	// Content is at most [MaxContentChars] characters.
	Content string
	// Attachments are attached to the message.
	Attachments []Attachment
	// EphemeralTo sends an ephemeral message only the given users can see. A
	// non-nil empty slice is invalid.
	EphemeralTo []UserID
	// AllowUserReactions controls whether users may add new reactions. If nil,
	// the server forbids them.
	AllowUserReactions *bool
	// Reactions make the bot add reactions after sending.
	Reactions []string
	// MessageType defaults to text.
	MessageType *MessageType
	QuoteID     *MessageID
	Nonce       *int64
}

// SendMarkdownMessageParams sends a Markdown message.
type SendMarkdownMessageParams struct {
	ChannelID ChannelID
	// Content is at most [MaxMarkdownChars] characters.
	Content string
	Title   *string
	// EphemeralTo sends an ephemeral message only the given users can see. A
	// non-nil empty slice is invalid.
	EphemeralTo []UserID
	QuoteID     *MessageID
	Nonce       *int64
}

// BatchSendMessageParams sends the same message to several channels.
type BatchSendMessageParams struct {
	// ChannelIDs are the destinations. At least one is required. The server
	// handles at most [MaxBatchChannels] per call and counts the rest as
	// failures.
	ChannelIDs         []ChannelID
	Content            string
	Attachments        []Attachment
	EphemeralTo        []UserID
	AllowUserReactions *bool
	Reactions          []string
	MessageType        *MessageType
}

// GetMessageParams identifies a message.
type GetMessageParams struct {
	ChannelID ChannelID
	MessageID MessageID
}

// EditMessageParams edits a message.
type EditMessageParams struct {
	ChannelID ChannelID
	MessageID MessageID
	// Content is at most [MaxContentChars] characters.
	Content string
	// Attachments replaces the original attachments when non-nil. A non-nil
	// empty slice removes all attachments; nil leaves them unchanged.
	Attachments []Attachment
}

// RetractMessageParams retracts a message.
type RetractMessageParams struct {
	ChannelID ChannelID
	MessageID MessageID
}

// SetReactionParams adds or removes a reaction.
type SetReactionParams struct {
	ChannelID ChannelID
	MessageID MessageID
	Name      string
	// Enabled adds the reaction when true. Nil defaults to true; use
	// new(false) to remove it.
	Enabled *bool
}

// SetMessageSlotsParams clicks cells on a card message on behalf of a member.
type SetMessageSlotsParams struct {
	ChannelID ChannelID
	MessageID MessageID
	MemberID  UserID
	// Slots are like count_1 or user_2, at most [MaxMessageSlots].
	Slots []string
}

var (
	getMessageErrorKinds = map[int]ServiceErrorKind{
		1002: ServiceKindNotFound,
		1200: ServiceKindPermissionDenied,
		1212: ServiceKindBotBanned,
		2402: ServiceKindUnknownChannelType,
		1119: ServiceKindUserLogoff,
	}
	setMessageSlotsErrorKinds = map[int]ServiceErrorKind{
		1002: ServiceKindChannelNotFound,
		1200: ServiceKindPermissionDenied,
		2403: ServiceKindMessageNotFound,
		1012: ServiceKindTooFrequent,
		2404: ServiceKindDirectMessageDisabled,
		2405: ServiceKindBlocked,
		2406: ServiceKindNoSharedCommunity,
	}
)

// SendMessage sends a message. POST /bot/v1/messages
func (c *client) SendMessage(ctx context.Context, params SendMessageParams) (SentMessage, error) {
	if params.ChannelID.IsZero() {
		return SentMessage{}, &BuildError{Field: "channel_id", Reason: "is required"}
	}
	body, err := messageBodyJSON(
		params.Content,
		params.Attachments,
		params.EphemeralTo,
		params.AllowUserReactions,
		params.Reactions,
		params.MessageType,
	)
	if err != nil {
		return SentMessage{}, err
	}
	body["channel_id"] = params.ChannelID.String()
	if params.QuoteID != nil {
		body["quote_id"] = params.QuoteID.String()
	}
	if params.Nonce != nil {
		body["nonce"] = strconv.FormatInt(*params.Nonce, 10)
	}
	data, err := c.do(ctx, "send_message", http.MethodPost, "/v1/messages", nil, body, nil)
	if err != nil {
		return SentMessage{}, err
	}
	return sentMessage("send_message", data)
}

// SendMarkdownMessage sends a Markdown message. POST /bot/v1/md_messages
//
// The dialect matches Discord: bold is only **text**, __text__ is underline,
// and a single newline is a line break. A channel reference is <#channel_id>.
func (c *client) SendMarkdownMessage(ctx context.Context, params SendMarkdownMessageParams) (SentMessage, error) {
	if params.ChannelID.IsZero() {
		return SentMessage{}, &BuildError{Field: "channel_id", Reason: "is required"}
	}
	if count := runeLen(params.Content); count > MaxMarkdownChars {
		return SentMessage{}, &BuildError{
			Field:  "content",
			Reason: fmt.Sprintf("%d characters exceeds the limit of %d", count, MaxMarkdownChars),
		}
	}
	body := map[string]any{
		"channel_id": params.ChannelID.String(),
		"content":    params.Content,
	}
	if params.Title != nil {
		body["title"] = *params.Title
	}
	if params.EphemeralTo != nil {
		if len(params.EphemeralTo) == 0 {
			return SentMessage{}, &BuildError{Field: "ephemeral_to", Reason: "needs at least one user"}
		}
		body["ephemeral"] = true
		body["user_ids"] = idsToStrings(params.EphemeralTo)
	}
	if params.QuoteID != nil {
		body["quote_id"] = params.QuoteID.String()
	}
	if params.Nonce != nil {
		body["nonce"] = strconv.FormatInt(*params.Nonce, 10)
	}
	data, err := c.do(ctx, "send_markdown_message", http.MethodPost, "/v1/md_messages", nil, body, nil)
	if err != nil {
		return SentMessage{}, err
	}
	return sentMessage("send_markdown_message", data)
}

// BatchSendMessage sends the same message to several channels.
// POST /bot/v1/messages/batch
//
// This API does not return a service error. Channels that fail to send are
// listed in [BatchSendResult.FailedChannelIDs].
func (c *client) BatchSendMessage(ctx context.Context, params BatchSendMessageParams) (BatchSendResult, error) {
	if len(params.ChannelIDs) == 0 {
		return BatchSendResult{}, &BuildError{Field: "channel_ids", Reason: "needs at least one channel"}
	}
	item, err := messageBodyJSON(
		params.Content,
		params.Attachments,
		params.EphemeralTo,
		params.AllowUserReactions,
		params.Reactions,
		params.MessageType,
	)
	if err != nil {
		return BatchSendResult{}, err
	}
	item["channel_ids"] = idsToStrings(params.ChannelIDs)
	body := map[string]any{"items": []map[string]any{item}}
	data, err := c.do(ctx, "batch_send_message", http.MethodPost, "/v1/messages/batch", nil, body, nil)
	if err != nil {
		return BatchSendResult{}, err
	}
	failed, err := decodeList[ChannelID](data)
	if err != nil {
		return BatchSendResult{}, err
	}
	return BatchSendResult{FailedChannelIDs: failed}, nil
}

// GetMessage looks up a channel message by ID.
// GET /bot/v1/channels/{channel_id}/messages/{message_id}
//
// A retracted or deleted message is treated as missing.
func (c *client) GetMessage(ctx context.Context, params GetMessageParams) (ChannelMessage, error) {
	if params.ChannelID.IsZero() {
		return ChannelMessage{}, &BuildError{Field: "channel_id", Reason: "is required"}
	}
	if params.MessageID.IsZero() {
		return ChannelMessage{}, &BuildError{Field: "message_id", Reason: "is required"}
	}
	path := fmt.Sprintf("/v1/channels/%s/messages/%s", params.ChannelID, params.MessageID)
	data, err := c.do(ctx, "get_message", http.MethodGet, path, nil, nil, getMessageErrorKinds)
	if err != nil {
		return ChannelMessage{}, err
	}
	return decodeData[ChannelMessage](data)
}

// EditMessage edits a message. PATCH /bot/v1/messages/{message_id}
func (c *client) EditMessage(ctx context.Context, params EditMessageParams) error {
	if params.ChannelID.IsZero() {
		return &BuildError{Field: "channel_id", Reason: "is required"}
	}
	if params.MessageID.IsZero() {
		return &BuildError{Field: "message_id", Reason: "is required"}
	}
	if count := runeLen(params.Content); count > MaxContentChars {
		return &BuildError{
			Field:  "content",
			Reason: fmt.Sprintf("%d characters exceeds the limit of %d", count, MaxContentChars),
		}
	}
	body := map[string]any{
		"channel_id": params.ChannelID.String(),
		"content":    params.Content,
	}
	if params.Attachments != nil {
		body["attachments"] = params.Attachments
	}
	path := fmt.Sprintf("/v1/messages/%s", params.MessageID)
	_, err := c.do(ctx, "edit_message", http.MethodPatch, path, nil, body, nil)
	return err
}

// RetractMessage retracts a message.
// DELETE /bot/v1/channels/{channel_id}/messages/{message_id}
func (c *client) RetractMessage(ctx context.Context, params RetractMessageParams) error {
	if params.ChannelID.IsZero() {
		return &BuildError{Field: "channel_id", Reason: "is required"}
	}
	if params.MessageID.IsZero() {
		return &BuildError{Field: "message_id", Reason: "is required"}
	}
	path := fmt.Sprintf("/v1/channels/%s/messages/%s", params.ChannelID, params.MessageID)
	_, err := c.do(ctx, "retract_message", http.MethodDelete, path, nil, nil, nil)
	return err
}

// SetReaction adds or removes a reaction on a message.
// PATCH /bot/v1/channels/{channel_id}/messages/{message_id}/reaction
func (c *client) SetReaction(ctx context.Context, params SetReactionParams) error {
	if params.ChannelID.IsZero() {
		return &BuildError{Field: "channel_id", Reason: "is required"}
	}
	if params.MessageID.IsZero() {
		return &BuildError{Field: "message_id", Reason: "is required"}
	}
	if params.Name == "" {
		return &BuildError{Field: "name", Reason: "is required"}
	}
	enabled := true
	if params.Enabled != nil {
		enabled = *params.Enabled
	}
	body := map[string]any{"name": params.Name, "enable": enabled}
	path := fmt.Sprintf("/v1/channels/%s/messages/%s/reaction", params.ChannelID, params.MessageID)
	_, err := c.do(ctx, "set_reaction", http.MethodPatch, path, nil, body, nil)
	return err
}

// SetMessageSlots clicks the cells on a card message on behalf of a member.
// POST /bot/v1/messages/keys
func (c *client) SetMessageSlots(ctx context.Context, params SetMessageSlotsParams) error {
	if params.ChannelID.IsZero() {
		return &BuildError{Field: "channel_id", Reason: "is required"}
	}
	if params.MessageID.IsZero() {
		return &BuildError{Field: "message_id", Reason: "is required"}
	}
	if params.MemberID.IsZero() {
		return &BuildError{Field: "member_id", Reason: "is required"}
	}
	if len(params.Slots) == 0 {
		return &BuildError{Field: "slot", Reason: "is required"}
	}
	if len(params.Slots) > MaxMessageSlots {
		return &BuildError{Field: "slot", Reason: fmt.Sprintf("at most %d slots", MaxMessageSlots)}
	}
	for _, slot := range params.Slots {
		if !validSlot(slot) {
			return &BuildError{
				Field:  "slot",
				Reason: fmt.Sprintf("`%s` is not like `count_1` or `user_1`", slot),
			}
		}
	}
	body := map[string]any{
		"keys":       params.Slots,
		"member_id":  params.MemberID.String(),
		"message_id": params.MessageID.String(),
		"channel_id": params.ChannelID.String(),
	}
	_, err := c.do(ctx, "set_message_slots", http.MethodPost, "/v1/messages/keys", nil, body, setMessageSlotsErrorKinds)
	return err
}

func sentMessage(operation string, data json.RawMessage) (SentMessage, error) {
	if isEmptyData(data) {
		return SentMessage{}, &DecodeError{Reason: "response is missing the `data` field"}
	}
	var wire struct {
		MessageID *MessageID `json:"message_id"`
	}
	if err := json.Unmarshal(data, &wire); err != nil {
		return SentMessage{}, &DecodeError{Reason: err.Error(), Body: truncateBody(data), Cause: err}
	}
	if wire.MessageID == nil {
		return SentMessage{}, &DecodeError{
			Reason: "response is missing the `message_id` field",
			Body:   truncateBody(data),
		}
	}
	if wire.MessageID.IsZero() {
		return SentMessage{}, &ServiceError{
			Operation: operation,
			Kind:      ServiceKindNotDelivered,
			Message:   "the server reported success but returned no message id",
		}
	}
	return SentMessage{MessageID: *wire.MessageID}, nil
}

func validSlot(slot string) bool {
	prefix, index, ok := strings.Cut(slot, "_")
	if !ok || prefix == "" || index == "" {
		return false
	}
	for i := 0; i < len(prefix); i++ {
		ch := prefix[i]
		letter := ch >= 'a' && ch <= 'z' || ch >= 'A' && ch <= 'Z'
		digit := ch >= '0' && ch <= '9'
		if !letter && !digit {
			return false
		}
	}
	for i := 0; i < len(index); i++ {
		if index[i] < '0' || index[i] > '9' {
			return false
		}
	}
	_, err := strconv.ParseInt(index, 10, 32)
	return err == nil
}
