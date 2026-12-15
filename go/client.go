package teamgaga

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"mime/multipart"
	"net"
	"net/http"
	"net/textproto"
	"net/url"
	"strconv"
	"strings"
)

const (
	// MaxContentChars is the maximum body length of a normal message or an edit.
	MaxContentChars = 5000
	// MaxMarkdownChars is the maximum length of Markdown source.
	MaxMarkdownChars = 6000
	// MaxBatchChannels is the most channels one batch send handles. The server
	// counts channels beyond it as failures.
	MaxBatchChannels = 10
	// MaxMessageSlots is the most message slots that can be set in one call.
	MaxMessageSlots = 3
	// MaxCommands is the most commands one bot can install.
	MaxCommands = 25
	// MaxRoleMembersPage is the maximum page size for a role member list.
	MaxRoleMembersPage = 50
)

// Client is the TeamGaGa Bot client. It embeds the per-area interfaces, so a
// caller can accept only the capability it needs.
type Client interface {
	// Config returns the normalized configuration.
	Config() Config
	Users
	Communities
	Channels
	Messages
	Images
	Circles
	Commands
	Pusher
}

// Users covers the bot's own profile, user profiles, and user cards.
type Users interface {
	GetMe(ctx context.Context) (Bot, error)
	GetUser(ctx context.Context, params GetUserParams) (User, error)
	SetUserCard(ctx context.Context, params SetUserCardParams) error
	DeleteUserCard(ctx context.Context, params DeleteUserCardParams) error
}

// Communities covers community information, members, roles, and invite codes.
type Communities interface {
	GetCommunity(ctx context.Context, params GetCommunityParams) (Community, error)
	GetMemberCount(ctx context.Context, params GetMemberCountParams) (uint64, error)
	GetCommunityOwner(ctx context.Context, params GetCommunityOwnerParams) (UserID, error)
	ListMembers(ctx context.Context, params ListMembersParams) ([]User, error)
	ListRoles(ctx context.Context, params ListRolesParams) ([]Role, error)
	ListRoleMembers(ctx context.Context, params ListRoleMembersParams) ([]User, error)
	UpdateMemberRoles(ctx context.Context, params UpdateMemberRolesParams) error
	UnbanMember(ctx context.Context, params UnbanMemberParams) error
	MuteMember(ctx context.Context, params MuteMemberParams) error
	UnmuteMember(ctx context.Context, params UnmuteMemberParams) error
	GetInviteCodeStatus(ctx context.Context, params GetInviteCodeStatusParams) (InviteCodeStatus, error)
}

// Channels covers the channel list and link-channel management.
type Channels interface {
	ListChannels(ctx context.Context, params ListChannelsParams) ([]Channel, error)
	CreateLinkChannel(ctx context.Context, params CreateLinkChannelParams) (CreatedChannel, error)
	UpdateLinkChannel(ctx context.Context, params UpdateLinkChannelParams) error
}

// Messages covers sending, reading, editing, and retracting messages.
type Messages interface {
	SendMessage(ctx context.Context, params SendMessageParams) (SentMessage, error)
	SendMarkdownMessage(ctx context.Context, params SendMarkdownMessageParams) (SentMessage, error)
	BatchSendMessage(ctx context.Context, params BatchSendMessageParams) (BatchSendResult, error)
	GetMessage(ctx context.Context, params GetMessageParams) (ChannelMessage, error)
	EditMessage(ctx context.Context, params EditMessageParams) error
	RetractMessage(ctx context.Context, params RetractMessageParams) error
	SetReaction(ctx context.Context, params SetReactionParams) error
	SetMessageSlots(ctx context.Context, params SetMessageSlotsParams) error
}

// Images covers uploading images and building image attachments.
type Images interface {
	UploadImage(ctx context.Context, params UploadImageParams) (UploadedImage, error)
	AttachmentFromURL(ctx context.Context, url string) (Attachment, error)
}

// Circles covers circle topics and publishing posts.
type Circles interface {
	ListTopics(ctx context.Context, params ListTopicsParams) ([]Topic, error)
	CreatePost(ctx context.Context, params CreatePostParams) (CreatedPost, error)
}

// Commands covers slash-command installation, update, and deletion.
type Commands interface {
	InstallCommands(ctx context.Context, params InstallCommandsParams) error
	UpdateCommand(ctx context.Context, params UpdateCommandParams) error
	DeleteCommand(ctx context.Context, params DeleteCommandParams) error
}

// Pusher opens push connections.
type Pusher interface {
	Push(ctx context.Context, options PushOptions) (PushStream, error)
}

type client struct {
	config Config
	http   *http.Client
}

// NewClient creates a client from a Bot Token alone. Every other setting uses
// its default.
func NewClient(token string) (Client, error) {
	cfg, err := NewConfig(ConfigOptions{Token: token})
	if err != nil {
		return nil, err
	}
	return NewClientWithConfig(cfg)
}

// NewClientWithConfig creates a client from an explicit configuration. A nil
// HTTPClient or Logger is replaced by a private default.
func NewClientWithConfig(cfg Config) (Client, error) {
	normalized, err := finalizeConfig(cfg)
	if err != nil {
		return nil, err
	}
	return &client{config: normalized, http: normalized.HTTPClient}, nil
}

// NewClientFromEnv creates a client from TGG_BOT_TOKEN and TGG_BASE_URL.
func NewClientFromEnv() (Client, error) {
	cfg, err := LoadConfigFromEnv()
	if err != nil {
		return nil, err
	}
	return NewClientWithConfig(cfg)
}

func (c *client) Config() Config { return c.config }

type envelope struct {
	Status  bool            `json:"status"`
	Code    int             `json:"code"`
	Message string          `json:"message"`
	Data    json.RawMessage `json:"data"`
}

const (
	codeTokenError  = 1103
	codeAppDisabled = 4003
)

func (c *client) do(
	ctx context.Context,
	operation string,
	method string,
	path string,
	query url.Values,
	body any,
	kinds map[int]ServiceErrorKind,
) (json.RawMessage, error) {
	var payload []byte
	contentType := ""
	if body != nil {
		encoded, err := json.Marshal(body)
		if err != nil {
			return nil, &BuildError{Field: "body", Reason: "cannot encode request: " + err.Error()}
		}
		payload = encoded
		contentType = "application/json"
	}
	return c.send(ctx, operation, method, path, query, payload, contentType, kinds)
}

func (c *client) doMultipart(
	ctx context.Context,
	operation string,
	path string,
	fieldName string,
	filename string,
	contentType string,
	data []byte,
	kinds map[int]ServiceErrorKind,
) (json.RawMessage, error) {
	var buf bytes.Buffer
	writer := multipart.NewWriter(&buf)
	header := make(textproto.MIMEHeader)
	header.Set("Content-Disposition", multipartContentDisposition(fieldName, filename))
	header.Set("Content-Type", contentType)
	part, err := writer.CreatePart(header)
	if err != nil {
		return nil, &BuildError{Field: "body", Reason: "cannot encode request: " + err.Error()}
	}
	if _, err := part.Write(data); err != nil {
		return nil, &BuildError{Field: "body", Reason: "cannot encode request: " + err.Error()}
	}
	if err := writer.Close(); err != nil {
		return nil, &BuildError{Field: "body", Reason: "cannot encode request: " + err.Error()}
	}
	return c.send(ctx, operation, http.MethodPost, path, nil, buf.Bytes(), writer.FormDataContentType(), kinds)
}

func (c *client) send(
	ctx context.Context,
	operation string,
	method string,
	path string,
	query url.Values,
	payload []byte,
	contentType string,
	kinds map[int]ServiceErrorKind,
) (json.RawMessage, error) {
	var body io.Reader
	if payload != nil {
		body = bytes.NewReader(payload)
	}

	endpoint := strings.TrimRight(c.config.BaseURL, "/") + "/bot" + path
	if len(query) > 0 {
		endpoint += "?" + query.Encode()
	}

	requestCtx := ctx
	if c.config.Timeout > 0 {
		var cancel context.CancelFunc
		requestCtx, cancel = context.WithTimeout(ctx, c.config.Timeout)
		defer cancel()
	}

	req, err := http.NewRequestWithContext(requestCtx, method, endpoint, body)
	if err != nil {
		return nil, mapTransportError(err)
	}
	req.Header.Set("Authorization", c.config.Token.authorization())
	req.Header.Set("User-Agent", UserAgent)
	if contentType != "" {
		req.Header.Set("Content-Type", contentType)
	}
	c.config.Logger.Debug("teamgaga request", "method", method, "path", path)

	resp, err := c.http.Do(req)
	if err != nil {
		return nil, mapTransportError(err)
	}
	defer resp.Body.Close()

	raw, err := io.ReadAll(resp.Body)
	if err != nil {
		return nil, mapTransportError(err)
	}

	switch resp.StatusCode {
	case http.StatusTooManyRequests:
		return nil, &RateLimitedError{}
	case http.StatusUnauthorized:
		return nil, &UnauthorizedError{}
	case http.StatusForbidden:
		return nil, &AppDisabledError{}
	}

	var env envelope
	if err := json.Unmarshal(raw, &env); err != nil {
		if resp.StatusCode >= 200 && resp.StatusCode < 300 {
			return nil, &DecodeError{
				Reason: err.Error(),
				Body:   truncateBody(raw),
				Cause:  err,
			}
		}
		return nil, &HTTPStatusError{Status: resp.StatusCode, Body: truncateBody(raw)}
	}

	if env.Status {
		return env.Data, nil
	}
	switch env.Code {
	case codeTokenError:
		return nil, &UnauthorizedError{}
	case codeAppDisabled:
		return nil, &AppDisabledError{}
	}
	kind := kinds[env.Code]
	code := env.Code
	return nil, &ServiceError{
		Operation: operation,
		Kind:      kind,
		Code:      &code,
		Message:   env.Message,
	}
}

func mapTransportError(err error) error {
	if errors.Is(err, context.Canceled) {
		return &CanceledError{Cause: err}
	}
	if errors.Is(err, context.DeadlineExceeded) {
		return &RequestTimeoutError{}
	}
	if urlErr, ok := errors.AsType[*url.Error](err); ok && urlErr.Timeout() {
		return &RequestTimeoutError{}
	}
	if netErr, ok := errors.AsType[net.Error](err); ok && netErr.Timeout() {
		return &RequestTimeoutError{}
	}
	return &NetworkError{Detail: err.Error(), Cause: err}
}

func decodeData[T any](data json.RawMessage) (T, error) {
	var value T
	if isEmptyData(data) {
		return value, &DecodeError{Reason: "response is missing the `data` field"}
	}
	if err := json.Unmarshal(data, &value); err != nil {
		return value, &DecodeError{
			Reason: err.Error(),
			Body:   truncateBody(data),
			Cause:  err,
		}
	}
	return value, nil
}

func decodeList[T any](data json.RawMessage) ([]T, error) {
	values := []T{}
	if isEmptyData(data) {
		return values, nil
	}
	if err := json.Unmarshal(data, &values); err != nil {
		return nil, &DecodeError{
			Reason: err.Error(),
			Body:   truncateBody(data),
			Cause:  err,
		}
	}
	if values == nil {
		values = []T{}
	}
	return values, nil
}

func isEmptyData(data json.RawMessage) bool {
	trimmed := bytes.TrimSpace(data)
	return len(trimmed) == 0 || bytes.Equal(trimmed, []byte("null"))
}

func queryValue(query url.Values, key string, value uint64) {
	query.Set(key, strconv.FormatUint(value, 10))
}

func idsToStrings[T ~uint64](ids []T) []string {
	out := make([]string, 0, len(ids))
	for _, id := range ids {
		out = append(out, strconv.FormatUint(uint64(id), 10))
	}
	return out
}

func runeLen(text string) int {
	return len([]rune(text))
}

func messageBodyJSON(
	content string,
	attachments []Attachment,
	ephemeralTo []UserID,
	allowUserReactions *bool,
	reactions []string,
	messageType *MessageType,
) (map[string]any, error) {
	if runeLen(content) > MaxContentChars {
		return nil, &BuildError{
			Field:  "content",
			Reason: fmt.Sprintf("%d characters exceeds the limit of %d", runeLen(content), MaxContentChars),
		}
	}
	body := map[string]any{"content": content}
	if len(attachments) > 0 {
		body["attachments"] = attachments
	}
	if ephemeralTo != nil {
		if len(ephemeralTo) == 0 {
			return nil, &BuildError{Field: "ephemeral_to", Reason: "needs at least one user"}
		}
		body["ephemeral"] = true
		body["user_ids"] = idsToStrings(ephemeralTo)
	}
	if allowUserReactions != nil {
		body["disable_reactions"] = !*allowUserReactions
	}
	if len(reactions) > 0 {
		items := make([]map[string]any, 0, len(reactions))
		for _, name := range reactions {
			items = append(items, map[string]any{"name": name})
		}
		body["reactions"] = items
	}
	if messageType != nil {
		body["type"] = int(*messageType)
	}
	return body, nil
}
