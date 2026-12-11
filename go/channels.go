package teamgaga

import (
	"context"
	"fmt"
	"net/http"
	"strings"
)

// ListChannelsParams identifies a community.
type ListChannelsParams struct {
	CommunityID CommunityID
}

// CreateLinkChannelParams creates a link channel.
type CreateLinkChannelParams struct {
	CommunityID CommunityID
	// Name is 1-100 characters after trimming.
	Name string
	// Link is 1-1024 characters and must start with https:// or teamgaga://.
	Link string
	// ParentID places the channel under a category. Nil leaves it at the top
	// level.
	ParentID *ChannelID
}

// UpdateLinkChannelParams updates the destination link of a link channel.
type UpdateLinkChannelParams struct {
	CommunityID CommunityID
	ChannelID   ChannelID
	// Link is 1-1024 characters and must start with https:// or teamgaga://.
	Link string
}

var (
	createLinkChannelErrorKinds = map[int]ServiceErrorKind{
		1200: ServiceKindPermissionDenied,
	}
	updateLinkChannelErrorKinds = map[int]ServiceErrorKind{
		1002: ServiceKindChannelNotFound,
		1200: ServiceKindPermissionDenied,
	}
)

// ListChannels lists a community's channels.
// GET /bot/v1/communities/{community_id}/channels
//
// A community that does not exist returns an empty list, not an error.
func (c *client) ListChannels(ctx context.Context, params ListChannelsParams) ([]Channel, error) {
	if params.CommunityID.IsZero() {
		return nil, &BuildError{Field: "community_id", Reason: "is required"}
	}
	path := fmt.Sprintf("/v1/communities/%s/channels", params.CommunityID)
	data, err := c.do(ctx, "list_channels", http.MethodGet, path, nil, nil, nil)
	if err != nil {
		return nil, err
	}
	return decodeList[Channel](data)
}

// CreateLinkChannel creates a link channel.
// POST /bot/v1/communities/{community_id}/channels
//
// Only link channels can be created. The bot needs the Manage Channels
// permission.
func (c *client) CreateLinkChannel(ctx context.Context, params CreateLinkChannelParams) (CreatedChannel, error) {
	if params.CommunityID.IsZero() {
		return CreatedChannel{}, &BuildError{Field: "community_id", Reason: "is required"}
	}
	name := strings.TrimSpace(params.Name)
	if count := runeLen(name); count < 1 || count > 100 {
		return CreatedChannel{}, &BuildError{Field: "name", Reason: "must be 1-100 characters"}
	}
	link, err := checkLink(params.Link)
	if err != nil {
		return CreatedChannel{}, err
	}
	body := map[string]any{"name": name, "link": link}
	if params.ParentID != nil {
		body["parent_id"] = params.ParentID.String()
	}
	path := fmt.Sprintf("/v1/communities/%s/channels", params.CommunityID)
	data, err := c.do(ctx, "create_link_channel", http.MethodPost, path, nil, body, createLinkChannelErrorKinds)
	if err != nil {
		return CreatedChannel{}, err
	}
	created, err := decodeData[CreatedChannel](data)
	if err != nil {
		return CreatedChannel{}, err
	}
	if created.ChannelID.IsZero() {
		return CreatedChannel{}, &DecodeError{
			Reason: "response is missing the `channel_id` field",
			Body:   truncateBody(data),
		}
	}
	return created, nil
}

// UpdateLinkChannel updates the destination link of a link channel.
// PATCH /bot/v1/communities/{community_id}/channels/{channel_id}
func (c *client) UpdateLinkChannel(ctx context.Context, params UpdateLinkChannelParams) error {
	if params.CommunityID.IsZero() {
		return &BuildError{Field: "community_id", Reason: "is required"}
	}
	if params.ChannelID.IsZero() {
		return &BuildError{Field: "channel_id", Reason: "is required"}
	}
	link, err := checkLink(params.Link)
	if err != nil {
		return err
	}
	path := fmt.Sprintf("/v1/communities/%s/channels/%s", params.CommunityID, params.ChannelID)
	_, err = c.do(ctx, "update_link_channel", http.MethodPatch, path, nil,
		map[string]any{"link": link}, updateLinkChannelErrorKinds)
	return err
}

func checkLink(link string) (string, error) {
	link = strings.TrimSpace(link)
	if count := runeLen(link); count < 1 || count > 1024 {
		return "", &BuildError{Field: "link", Reason: "must be 1-1024 characters"}
	}
	if !strings.HasPrefix(link, "https://") && !strings.HasPrefix(link, "teamgaga://") {
		return "", &BuildError{Field: "link", Reason: "must start with https:// or teamgaga://"}
	}
	return link, nil
}
