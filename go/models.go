package teamgaga

import (
	"encoding/json"
	"fmt"
	"strconv"
	"strings"
)

// ChannelType is a channel type. The raw number is kept; compare it with the
// constants below.
type ChannelType int8

const (
	// ChannelTypeText is a text channel.
	ChannelTypeText ChannelType = 0
	// ChannelTypeLink is a link channel.
	ChannelTypeLink ChannelType = 13
	// ChannelTypeCategory is a category.
	ChannelTypeCategory ChannelType = 127
)

// MessageType is a message type. The raw number is kept; compare it with the
// constants below.
type MessageType int8

const (
	// MessageTypeText is a text message (the default).
	MessageTypeText MessageType = 0
	// MessageTypeRichText is a rich-text message. Its body is a JSON string. A
	// Markdown message becomes this type once sent.
	MessageTypeRichText MessageType = 7
	// MessageTypeSignIn is a check-in message.
	MessageTypeSignIn MessageType = 15
	// MessageTypeActivityTask is an activity-task card. Its body is card JSON.
	MessageTypeActivityTask MessageType = 18
)

// InviteCodeState is an invite-code state. An unrecognized state is kept as the
// raw string.
type InviteCodeState string

const (
	// InviteCodeStateValid means the code is valid.
	InviteCodeStateValid InviteCodeState = "valid"
	// InviteCodeStateExpired means the code expired, or its use count is
	// exhausted.
	InviteCodeStateExpired InviteCodeState = "expired"
	// InviteCodeStateInvalid means the code does not exist, was replaced, or is
	// otherwise unusable.
	InviteCodeStateInvalid InviteCodeState = "invalid"
)

// Permissions is a 64-bit permission mask.
type Permissions uint64

// Uint64 returns the raw mask.
func (p Permissions) Uint64() uint64 { return uint64(p) }

// UnmarshalJSON accepts a decimal string or a JSON number. A negative number is
// interpreted as its two's-complement bit pattern.
func (p *Permissions) UnmarshalJSON(data []byte) error {
	text := strings.TrimSpace(string(data))
	if text == "" || text == "null" {
		return fmt.Errorf("permissions is empty")
	}
	if text[0] == '"' {
		var value string
		if err := json.Unmarshal(data, &value); err != nil {
			return err
		}
		text = strings.TrimSpace(value)
	}
	if text == "" {
		return fmt.Errorf("permissions is empty")
	}
	if strings.HasPrefix(text, "-") {
		v, err := strconv.ParseInt(text, 10, 64)
		if err != nil {
			return fmt.Errorf("invalid permissions %q: %w", text, err)
		}
		*p = Permissions(uint64(v))
		return nil
	}
	v, err := strconv.ParseUint(text, 10, 64)
	if err != nil {
		return fmt.Errorf("invalid permissions %q: %w", text, err)
	}
	*p = Permissions(v)
	return nil
}

// Bot is the bot's own profile.
type Bot struct {
	BotID          BotID
	Name           string
	Username       *string
	Permissions    Permissions
	BotType        int8
	Avatar         *string
	PrivacyMode    int8
	CreatedAt      int64
	TermsOfService *string
	PrivacyPolicy  *string
}

// UnmarshalJSON enforces the required fields.
func (b *Bot) UnmarshalJSON(data []byte) error {
	var w struct {
		BotID          *BotID       `json:"bot_id"`
		Name           *string      `json:"name"`
		Username       *string      `json:"username"`
		Permissions    *Permissions `json:"permissions"`
		BotType        int8         `json:"type"`
		Avatar         *string      `json:"avatar"`
		PrivacyMode    int8         `json:"privacy_mode"`
		CreatedAt      int64        `json:"created_at"`
		TermsOfService *string      `json:"terms_of_service"`
		PrivacyPolicy  *string      `json:"privacy_policy"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	botID, err := requiredField(w.BotID, "bot_id")
	if err != nil {
		return err
	}
	name, err := requiredField(w.Name, "name")
	if err != nil {
		return err
	}
	permissions, err := requiredField(w.Permissions, "permissions")
	if err != nil {
		return err
	}
	*b = Bot{
		BotID:          botID,
		Name:           name,
		Username:       w.Username,
		Permissions:    permissions,
		BotType:        w.BotType,
		Avatar:         w.Avatar,
		PrivacyMode:    w.PrivacyMode,
		CreatedAt:      w.CreatedAt,
		TermsOfService: w.TermsOfService,
		PrivacyPolicy:  w.PrivacyPolicy,
	}
	return nil
}

// Community is basic community information.
type Community struct {
	CommunityID CommunityID
	OwnerID     UserID
	Name        string
	Icon        string
	BannerImage *string
	Description string
	Private     bool
	Nickname    *string
}

// UnmarshalJSON enforces the required fields.
func (c *Community) UnmarshalJSON(data []byte) error {
	var w struct {
		CommunityID *CommunityID `json:"community_id"`
		OwnerID     *UserID      `json:"owner_id"`
		Name        *string      `json:"name"`
		Icon        string       `json:"icon"`
		BannerImage *string      `json:"banner_image"`
		Description string       `json:"description"`
		Private     bool         `json:"private"`
		Nickname    *string      `json:"nickname"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	communityID, err := requiredField(w.CommunityID, "community_id")
	if err != nil {
		return err
	}
	ownerID, err := requiredField(w.OwnerID, "owner_id")
	if err != nil {
		return err
	}
	name, err := requiredField(w.Name, "name")
	if err != nil {
		return err
	}
	*c = Community{
		CommunityID: communityID,
		OwnerID:     ownerID,
		Name:        name,
		Icon:        w.Icon,
		BannerImage: w.BannerImage,
		Description: w.Description,
		Private:     w.Private,
		Nickname:    w.Nickname,
	}
	return nil
}

// Channel is a channel.
type Channel struct {
	ChannelID   ChannelID
	CommunityID CommunityID
	// ParentID is the category the channel belongs to. A category is also a
	// channel. Zero means no category.
	ParentID    ChannelID
	Name        string
	Position    int32
	ChannelType ChannelType
	Description string
	Private     *bool
	Link        *string
}

// UnmarshalJSON enforces the required fields.
func (c *Channel) UnmarshalJSON(data []byte) error {
	var w struct {
		ChannelID   *ChannelID   `json:"channel_id"`
		CommunityID *CommunityID `json:"community_id"`
		ParentID    *ChannelID   `json:"parent_id"`
		Name        *string      `json:"name"`
		Position    int32        `json:"position"`
		ChannelType *ChannelType `json:"type"`
		Description string       `json:"description"`
		Private     *bool        `json:"private"`
		Link        *string      `json:"link"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	channelID, err := requiredField(w.ChannelID, "channel_id")
	if err != nil {
		return err
	}
	communityID, err := requiredField(w.CommunityID, "community_id")
	if err != nil {
		return err
	}
	parentID, err := requiredField(w.ParentID, "parent_id")
	if err != nil {
		return err
	}
	name, err := requiredField(w.Name, "name")
	if err != nil {
		return err
	}
	channelType, err := requiredField(w.ChannelType, "type")
	if err != nil {
		return err
	}
	*c = Channel{
		ChannelID:   channelID,
		CommunityID: communityID,
		ParentID:    parentID,
		Name:        name,
		Position:    w.Position,
		ChannelType: channelType,
		Description: w.Description,
		Private:     w.Private,
		Link:        w.Link,
	}
	return nil
}

// Role type values.
const (
	RoleTypeNormal   int8 = 0
	RoleTypeEveryone int8 = 1
	RoleTypeAdmin    int8 = 2
	RoleTypeSuper    int8 = 3
	// RoleTypeBot marks a bot's own role. It is the reliable way to tell bot
	// roles apart from roles users created.
	RoleTypeBot int8 = 4
)

// Role is a role.
type Role struct {
	CommunityID CommunityID
	RoleID      RoleID
	Name        string
	Permissions Permissions
	Color       uint32
	Visible     bool
	RoleType    int8
	Mentionable bool
	Position    int32
	// Tags is the server's raw tag JSON, for example `{"bot_id":123}`. It is
	// nil when the role has no tags. Bot roles carry one; ordinary roles
	// normally do not, but role creation accepts a tags value, so use RoleType
	// to classify a bot role.
	Tags *string
}

// UnmarshalJSON enforces the required fields.
func (r *Role) UnmarshalJSON(data []byte) error {
	var w struct {
		CommunityID *CommunityID `json:"community_id"`
		RoleID      *RoleID      `json:"role_id"`
		Name        *string      `json:"name"`
		Permissions *Permissions `json:"permissions"`
		Color       uint32       `json:"color"`
		Visible     bool         `json:"visible"`
		RoleType    int8         `json:"type"`
		Mentionable bool         `json:"mentionable"`
		Position    int32        `json:"position"`
		Tags        *string      `json:"tags"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	communityID, err := requiredField(w.CommunityID, "community_id")
	if err != nil {
		return err
	}
	roleID, err := requiredField(w.RoleID, "role_id")
	if err != nil {
		return err
	}
	name, err := requiredField(w.Name, "name")
	if err != nil {
		return err
	}
	permissions, err := requiredField(w.Permissions, "permissions")
	if err != nil {
		return err
	}
	*r = Role{
		CommunityID: communityID,
		RoleID:      roleID,
		Name:        name,
		Permissions: permissions,
		Color:       w.Color,
		Visible:     w.Visible,
		RoleType:    w.RoleType,
		Mentionable: w.Mentionable,
		Position:    w.Position,
		Tags:        w.Tags,
	}
	return nil
}

// User is a user. It comes from a user profile, the community member list, or a
// role member list.
type User struct {
	UserID   UserID
	Username string
	Nickname string
	Avatar   *string
	// RegisteredAt is the account registration time (Unix seconds), not the
	// time the user joined the community.
	RegisteredAt *int64
	// RoleIDs are the roles the user holds in the community.
	RoleIDs []RoleID
	// CommunityNickname is the nickname in the community.
	CommunityNickname *string
	// CommunityJoinedAt is the time the user joined the community (Unix
	// seconds). It is present only when the query includes a community and the
	// user is a member.
	CommunityJoinedAt *int64
	// IsBot reports whether this is a bot.
	IsBot *bool
}

// UnmarshalJSON enforces required fields and accepts the server's flag and
// numeric-string variants.
func (u *User) UnmarshalJSON(data []byte) error {
	var w struct {
		UserID            *UserID         `json:"user_id"`
		Username          *string         `json:"username"`
		Nickname          *string         `json:"nickname"`
		Avatar            *string         `json:"avatar"`
		JoinedAt          json.RawMessage `json:"joined_at"`
		RoleIDs           []RoleID        `json:"role_ids"`
		CommunityNickname *string         `json:"community_nickname"`
		CommunityJoinedAt json.RawMessage `json:"community_joined_at"`
		Bot               json.RawMessage `json:"bot"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	userID, err := requiredField(w.UserID, "user_id")
	if err != nil {
		return err
	}
	username, err := requiredField(w.Username, "username")
	if err != nil {
		return err
	}
	nickname, err := requiredField(w.Nickname, "nickname")
	if err != nil {
		return err
	}
	registeredAt, err := optionalFlexInt64(w.JoinedAt)
	if err != nil {
		return fmt.Errorf("field `joined_at`: %w", err)
	}
	communityJoinedAt, err := optionalFlexInt64(w.CommunityJoinedAt)
	if err != nil {
		return fmt.Errorf("field `community_joined_at`: %w", err)
	}
	isBot, err := optionalFlexBool(w.Bot)
	if err != nil {
		return fmt.Errorf("field `bot`: %w", err)
	}
	*u = User{
		UserID:            userID,
		Username:          username,
		Nickname:          nickname,
		Avatar:            w.Avatar,
		RegisteredAt:      registeredAt,
		RoleIDs:           w.RoleIDs,
		CommunityNickname: w.CommunityNickname,
		CommunityJoinedAt: communityJoinedAt,
		IsBot:             isBot,
	}
	return nil
}

// InviteCodeStatus is the result of looking up an invite code.
type InviteCodeStatus struct {
	Status      InviteCodeState
	CommunityID *CommunityID
	InviterID   *UserID
	ExpiresAt   *int64
}

// UnmarshalJSON enforces the required status field.
func (s *InviteCodeStatus) UnmarshalJSON(data []byte) error {
	var w struct {
		Status      *InviteCodeState `json:"status"`
		CommunityID *CommunityID     `json:"community_id"`
		InviterID   *UserID          `json:"inviter_id"`
		ExpiresAt   json.RawMessage  `json:"expires_at"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	status, err := requiredField(w.Status, "status")
	if err != nil {
		return err
	}
	expiresAt, err := optionalFlexInt64(w.ExpiresAt)
	if err != nil {
		return fmt.Errorf("field `expires_at`: %w", err)
	}
	*s = InviteCodeStatus{
		Status:      status,
		CommunityID: w.CommunityID,
		InviterID:   w.InviterID,
		ExpiresAt:   expiresAt,
	}
	return nil
}

// CreatedChannel is a newly created channel.
type CreatedChannel struct {
	ChannelID ChannelID `json:"channel_id"`
}

// ChannelMessage is a channel message looked up by ID. Retracted and deleted
// messages are not returned.
type ChannelMessage struct {
	MessageID   MessageID
	ChannelID   ChannelID
	CommunityID *CommunityID
	AuthorID    UserID
	MessageType MessageType
	Content     string
	IsUpdated   bool
}

// UnmarshalJSON enforces the required fields.
func (m *ChannelMessage) UnmarshalJSON(data []byte) error {
	var w struct {
		MessageID   *MessageID   `json:"message_id"`
		ChannelID   *ChannelID   `json:"channel_id"`
		CommunityID *CommunityID `json:"community_id"`
		AuthorID    *UserID      `json:"author_id"`
		MessageType *MessageType `json:"type"`
		Content     string       `json:"content"`
		IsUpdated   bool         `json:"is_updated"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	messageID, err := requiredField(w.MessageID, "message_id")
	if err != nil {
		return err
	}
	channelID, err := requiredField(w.ChannelID, "channel_id")
	if err != nil {
		return err
	}
	authorID, err := requiredField(w.AuthorID, "author_id")
	if err != nil {
		return err
	}
	messageType, err := requiredField(w.MessageType, "type")
	if err != nil {
		return err
	}
	*m = ChannelMessage{
		MessageID:   messageID,
		ChannelID:   channelID,
		CommunityID: w.CommunityID,
		AuthorID:    authorID,
		MessageType: messageType,
		Content:     w.Content,
		IsUpdated:   w.IsUpdated,
	}
	return nil
}

// SentMessage is a message that was sent.
type SentMessage struct {
	MessageID MessageID
}

// BatchSendResult is the result of a batch send.
type BatchSendResult struct {
	// FailedChannelIDs lists channels that failed to send. Empty means every
	// channel succeeded. The server does not return a per-channel reason.
	FailedChannelIDs []ChannelID
}

// Attachment is an attachment on a message or a post.
//
// For an image, build it with [NewAttachmentFromImageBytes] or
// [Images.AttachmentFromURL], which fill in the size, MIME type, dimensions, and
// blur hash.
type Attachment struct {
	Filename     string
	URL          string
	Size         uint32
	ContentType  *string
	Width        *uint32
	Height       *uint32
	Thumbnail    *string
	DurationSecs *float32
	// BlurHash is a blurred preview of an image, shown while it loads.
	BlurHash *string
}

// NewAttachment creates an attachment from its required fields.
func NewAttachment(filename, url string, size uint32) Attachment {
	return Attachment{Filename: filename, URL: url, Size: size}
}

type attachmentJSON struct {
	Filename     string   `json:"filename"`
	URL          string   `json:"url"`
	Size         uint32   `json:"size"`
	ContentType  *string  `json:"content_type,omitempty"`
	Width        *uint32  `json:"width,omitempty"`
	Height       *uint32  `json:"height,omitempty"`
	Thumbnail    *string  `json:"thumbnail,omitempty"`
	DurationSecs *float32 `json:"duration_secs,omitempty"`
	BlurHash     *string  `json:"blur_hash,omitempty"`
}

// MarshalJSON emits the wire representation.
func (a Attachment) MarshalJSON() ([]byte, error) {
	return json.Marshal(attachmentJSON{
		Filename:     a.Filename,
		URL:          a.URL,
		Size:         a.Size,
		ContentType:  a.ContentType,
		Width:        a.Width,
		Height:       a.Height,
		Thumbnail:    a.Thumbnail,
		DurationSecs: a.DurationSecs,
		BlurHash:     a.BlurHash,
	})
}

// UnmarshalJSON enforces the required fields.
func (a *Attachment) UnmarshalJSON(data []byte) error {
	var w struct {
		Filename     *string  `json:"filename"`
		URL          *string  `json:"url"`
		Size         *uint32  `json:"size"`
		ContentType  *string  `json:"content_type"`
		Width        *uint32  `json:"width"`
		Height       *uint32  `json:"height"`
		Thumbnail    *string  `json:"thumbnail"`
		DurationSecs *float32 `json:"duration_secs"`
		BlurHash     *string  `json:"blur_hash"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	filename, err := requiredField(w.Filename, "filename")
	if err != nil {
		return err
	}
	url, err := requiredField(w.URL, "url")
	if err != nil {
		return err
	}
	size, err := requiredField(w.Size, "size")
	if err != nil {
		return err
	}
	*a = Attachment{
		Filename:     filename,
		URL:          url,
		Size:         size,
		ContentType:  w.ContentType,
		Width:        w.Width,
		Height:       w.Height,
		Thumbnail:    w.Thumbnail,
		DurationSecs: w.DurationSecs,
		BlurHash:     w.BlurHash,
	}
	return nil
}

// UploadedImage is an image stored by [Images.UploadImage].
type UploadedImage struct {
	// URL is the URL of the image at its origin storage.
	URL string
	// CloudfrontURL is the CDN URL. It is nil when the platform has no CDN
	// configured.
	CloudfrontURL *string
	// Path is the storage path of the image.
	Path string
	// MD5 is the MD5 of the uploaded bytes, in lowercase hex.
	MD5 string
}

// BestURL returns the URL to put in an attachment: the CDN URL when there is
// one, otherwise URL.
func (u UploadedImage) BestURL() string {
	if u.CloudfrontURL != nil && *u.CloudfrontURL != "" {
		return *u.CloudfrontURL
	}
	return u.URL
}

// UnmarshalJSON enforces the required URL field.
func (u *UploadedImage) UnmarshalJSON(data []byte) error {
	var w struct {
		URL           *string `json:"url"`
		CloudfrontURL *string `json:"cloudfront_url"`
		Path          string  `json:"path"`
		MD5           string  `json:"md5"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	url, err := requiredField(w.URL, "url")
	if err != nil {
		return err
	}
	*u = UploadedImage{
		URL:           url,
		CloudfrontURL: w.CloudfrontURL,
		Path:          w.Path,
		MD5:           w.MD5,
	}
	return nil
}

// Topic is a topic in a circle.
type Topic struct {
	// TopicID is the topic ID.
	TopicID TopicID
	// Name is the topic name.
	Name string
	// PostNumber is the number of posts filed under the topic.
	PostNumber int32
	// PostPVNumber is the total views of those posts.
	PostPVNumber int32
	// PostLikeNumber is the total likes of those posts.
	PostLikeNumber int32
	// Position is the sort position within the circle.
	Position int32
}

// UnmarshalJSON enforces the required topic_id field.
func (t *Topic) UnmarshalJSON(data []byte) error {
	var w struct {
		TopicID        *TopicID `json:"topic_id"`
		Name           string   `json:"name"`
		PostNumber     int32    `json:"post_number"`
		PostPVNumber   int32    `json:"post_pv_number"`
		PostLikeNumber int32    `json:"post_like_number"`
		Position       int32    `json:"position"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	topicID, err := requiredField(w.TopicID, "topic_id")
	if err != nil {
		return err
	}
	*t = Topic{
		TopicID:        topicID,
		Name:           w.Name,
		PostNumber:     w.PostNumber,
		PostPVNumber:   w.PostPVNumber,
		PostLikeNumber: w.PostLikeNumber,
		Position:       w.Position,
	}
	return nil
}

// CreatedPost is a newly published post.
type CreatedPost struct {
	// PostID is the ID of the new post.
	PostID PostID
	// CommunityID is the community the circle belongs to.
	CommunityID CommunityID
	// ChannelID is the circle. A circle ID is a channel ID.
	ChannelID ChannelID
	// TopicID is the topic the post was filed under.
	TopicID *TopicID
}

// UnmarshalJSON enforces the required fields.
func (p *CreatedPost) UnmarshalJSON(data []byte) error {
	var w struct {
		PostID      *PostID      `json:"post_id"`
		CommunityID *CommunityID `json:"community_id"`
		ChannelID   *ChannelID   `json:"channel_id"`
		TopicID     *TopicID     `json:"topic_id"`
	}
	if err := json.Unmarshal(data, &w); err != nil {
		return err
	}
	postID, err := requiredField(w.PostID, "post_id")
	if err != nil {
		return err
	}
	communityID, err := requiredField(w.CommunityID, "community_id")
	if err != nil {
		return err
	}
	channelID, err := requiredField(w.ChannelID, "channel_id")
	if err != nil {
		return err
	}
	*p = CreatedPost{
		PostID:      postID,
		CommunityID: communityID,
		ChannelID:   channelID,
		TopicID:     w.TopicID,
	}
	return nil
}

// UserCardImage is an image on a user card.
type UserCardImage struct {
	URL         string `json:"url"`
	FileName    string `json:"file_name"`
	ContentType string `json:"content_type"`
	Size        uint64 `json:"size"`
	Width       uint64 `json:"width"`
	Height      uint64 `json:"height"`
}

// NewUserCardImage creates a card image.
func NewUserCardImage(url, fileName, contentType string, size, width, height uint64) UserCardImage {
	return UserCardImage{
		URL:         url,
		FileName:    fileName,
		ContentType: contentType,
		Size:        size,
		Width:       width,
		Height:      height,
	}
}

// UserCardLine is an extra information line on a user card.
type UserCardLine struct {
	Upper string `json:"upper"`
	Lower string `json:"lower"`
}

// UserCard is third-party information shown on a user's profile. Each user can
// have at most 5 cards in each community.
type UserCard struct {
	// Upper is the first line of the primary information.
	Upper string
	// Lower is the second line of the primary information.
	Lower *string
	// Image is the image on the primary information.
	Image *UserCardImage
	// Secondary is the extra information lines.
	Secondary []UserCardLine
}

// NewUserCard creates a card with the required upper line.
func NewUserCard(upper string) UserCard {
	return UserCard{Upper: upper}
}

type userCardPrimaryJSON struct {
	Upper string         `json:"upper"`
	Lower *string        `json:"lower,omitempty"`
	Image *UserCardImage `json:"image,omitempty"`
}

type userCardJSON struct {
	Primary   userCardPrimaryJSON `json:"primary"`
	Secondary []UserCardLine      `json:"secondary"`
}

// MarshalJSON emits the wire representation.
func (c UserCard) MarshalJSON() ([]byte, error) {
	secondary := c.Secondary
	if secondary == nil {
		secondary = []UserCardLine{}
	}
	return json.Marshal(userCardJSON{
		Primary: userCardPrimaryJSON{
			Upper: c.Upper,
			Lower: c.Lower,
			Image: c.Image,
		},
		Secondary: secondary,
	})
}

// CommandType describes how a command interacts.
type CommandType int8

const (
	// CommandTypeMiniProgram opens a mini program.
	CommandTypeMiniProgram CommandType = 0
	// CommandTypeH5 opens an H5 page.
	CommandTypeH5 CommandType = 1
	// CommandTypeApplicationCommand is an application command. When a user runs
	// it, the bot receives an InteractionCreate event.
	CommandTypeApplicationCommand CommandType = 3
)

// VisibleLevel says who can see a command.
type VisibleLevel int8

const (
	// VisibleLevelAll means everyone can see it (the default).
	VisibleLevelAll VisibleLevel = 0
	// VisibleLevelDirectMessage means it is visible in direct messages.
	VisibleLevelDirectMessage VisibleLevel = 1
	// VisibleLevelCommunityManager means it is visible to community managers.
	VisibleLevelCommunityManager VisibleLevel = 2
	// VisibleLevelCommunity means it is visible in the community.
	VisibleLevelCommunity VisibleLevel = 3
)

// DisplayMode says where a command is displayed.
type DisplayMode int8

const (
	// DisplayModeNormal shows it in the command list (the default).
	DisplayModeNormal DisplayMode = 0
	// DisplayModeCommonly shows it on the app's public profile page.
	DisplayModeCommonly DisplayMode = 1
)

// CommandOptionType is the value type of a command option.
type CommandOptionType int8

const (
	// CommandOptionTypeString is a string.
	CommandOptionTypeString CommandOptionType = 3
	// CommandOptionTypeInteger is an integer.
	CommandOptionTypeInteger CommandOptionType = 4
	// CommandOptionTypeBoolean is a boolean.
	CommandOptionTypeBoolean CommandOptionType = 5
)

// CommandChoice is a preset value for a command option.
type CommandChoice struct {
	Name  string
	Value any
}

// NewCommandChoice creates a preset value.
func NewCommandChoice(name string, value any) CommandChoice {
	return CommandChoice{Name: name, Value: value}
}

// CommandOption is a command option.
type CommandOption struct {
	Name        string
	Description *string
	Type        CommandOptionType
	Required    bool
	Choices     []CommandChoice
}

// NewCommandOption creates an option with the required fields.
func NewCommandOption(name string, optionType CommandOptionType) CommandOption {
	return CommandOption{Name: name, Type: optionType}
}

// Command is a slash-command definition used to install and update commands.
type Command struct {
	Name         string
	CommandType  CommandType
	Description  *string
	CommandID    *CommandID
	VisibleLevel VisibleLevel
	DisplayMode  *DisplayMode
	// Pin is a sort timestamp (Unix seconds).
	Pin *int64
	// Content is command content, for example a mini-program or H5 URL. Its
	// shape depends on the command type.
	Content any
	// Options are allowed only on application commands.
	Options []CommandOption
}

// NewCommand creates a command with the required fields.
func NewCommand(name string, commandType CommandType) Command {
	return Command{Name: name, CommandType: commandType, VisibleLevel: VisibleLevelAll}
}

// ValidateCommand applies the same local validation rules as the server.
func ValidateCommand(command Command) error {
	return validateCommand(command)
}

func validateCommand(command Command) error {
	if strings.TrimSpace(command.Name) == "" {
		return &BuildError{Field: "command", Reason: "command name must not be empty"}
	}
	if len(command.Options) > 0 && command.CommandType != CommandTypeApplicationCommand {
		return &BuildError{
			Field:  "command",
			Reason: fmt.Sprintf("command `%s`: only APPLICATION_COMMAND commands may have options", command.Name),
		}
	}
	for _, option := range command.Options {
		for _, choice := range option.Choices {
			if !choiceMatches(choice.Value, option.Type) {
				return &BuildError{
					Field: "command",
					Reason: fmt.Sprintf(
						"command `%s` option `%s`: choice `%s` does not match the option type",
						command.Name, option.Name, choice.Name,
					),
				}
			}
		}
	}
	return nil
}

func choiceMatches(value any, optionType CommandOptionType) bool {
	switch value.(type) {
	case bool:
		return optionType == CommandOptionTypeBoolean
	case string:
		return optionType == CommandOptionTypeString
	case int, int8, int16, int32, int64,
		uint, uint8, uint16, uint32, uint64:
		return optionType == CommandOptionTypeInteger
	case json.Number:
		_, err := value.(json.Number).Int64()
		return err == nil && optionType == CommandOptionTypeInteger
	default:
		return false
	}
}

func commandToJSON(command Command, commandID *CommandID) (map[string]any, error) {
	body := map[string]any{
		"name":          command.Name,
		"description":   command.Description,
		"visible_level": int(command.VisibleLevel),
		"type":          int(command.CommandType),
	}
	id := commandID
	if id == nil {
		id = command.CommandID
	}
	if id != nil {
		body["command_id"] = id.String()
	}
	if command.DisplayMode != nil {
		body["display_mode"] = int(*command.DisplayMode)
	}
	if command.Pin != nil {
		body["pin"] = *command.Pin
	}
	if command.Content != nil {
		body["content"] = command.Content
	}
	if len(command.Options) > 0 {
		options := make([]map[string]any, 0, len(command.Options))
		for _, option := range command.Options {
			value := map[string]any{
				"name":        option.Name,
				"description": option.Description,
				"type":        int(option.Type),
				"required":    option.Required,
			}
			if len(option.Choices) > 0 {
				choices := make([]map[string]any, 0, len(option.Choices))
				for _, choice := range option.Choices {
					choices = append(choices, map[string]any{
						"name":  choice.Name,
						"value": choice.Value,
					})
				}
				value["choices"] = choices
			}
			options = append(options, value)
		}
		body["options"] = options
	}
	return body, nil
}

func requiredField[T any](value *T, name string) (T, error) {
	if value == nil {
		var zero T
		return zero, fmt.Errorf("missing field `%s`", name)
	}
	return *value, nil
}

func optionalFlexInt64(raw json.RawMessage) (*int64, error) {
	text := strings.TrimSpace(string(raw))
	if text == "" || text == "null" {
		return nil, nil
	}
	if text[0] == '"' {
		var value string
		if err := json.Unmarshal(raw, &value); err != nil {
			return nil, err
		}
		text = strings.TrimSpace(value)
		if text == "" {
			return nil, nil
		}
	}
	value, err := strconv.ParseInt(text, 10, 64)
	if err != nil {
		return nil, fmt.Errorf("invalid integer %q: %w", text, err)
	}
	return &value, nil
}

func optionalFlexBool(raw json.RawMessage) (*bool, error) {
	text := strings.TrimSpace(string(raw))
	if text == "" || text == "null" {
		return nil, nil
	}
	switch text {
	case "true", `"true"`:
		value := true
		return &value, nil
	case "false", `"false"`:
		value := false
		return &value, nil
	case "0", `"0"`:
		value := false
		return &value, nil
	case "1", `"1"`:
		value := true
		return &value, nil
	default:
		return nil, fmt.Errorf("invalid flag %q", text)
	}
}

func optionalStringOrNumber(raw json.RawMessage) (*string, error) {
	text := strings.TrimSpace(string(raw))
	if text == "" || text == "null" {
		return nil, nil
	}
	if text[0] == '"' {
		var value string
		if err := json.Unmarshal(raw, &value); err != nil {
			return nil, err
		}
		return &value, nil
	}
	if _, err := strconv.ParseFloat(text, 64); err != nil {
		return nil, fmt.Errorf("invalid string or number %q", text)
	}
	return &text, nil
}
