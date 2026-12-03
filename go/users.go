package teamgaga

import (
	"context"
	"fmt"
	"net/http"
	"net/url"
)

// GetUserParams identifies a user and optionally chooses the community whose
// point of view is used.
type GetUserParams struct {
	UserID      UserID
	CommunityID *CommunityID
}

// SetUserCardParams sets a user card.
type SetUserCardParams struct {
	UserID         UserID
	CommunityID    CommunityID
	Card           UserCard
	ProviderUserID *string
}

// DeleteUserCardParams deletes the bot's card for a user.
type DeleteUserCardParams struct {
	UserID      UserID
	CommunityID CommunityID
}

var (
	setUserCardErrorKinds = map[int]ServiceErrorKind{
		1003: ServiceKindInvalidCard,
		1200: ServiceKindPermissionDenied,
	}
	deleteUserCardErrorKinds = map[int]ServiceErrorKind{
		1003: ServiceKindInvalidRequest,
		1200: ServiceKindPermissionDenied,
	}
)

// GetMe looks up the bot's own profile. GET /bot/v1/me
func (c *client) GetMe(ctx context.Context) (Bot, error) {
	data, err := c.do(ctx, "get_me", http.MethodGet, "/v1/me", nil, nil, nil)
	if err != nil {
		return Bot{}, err
	}
	return decodeData[Bot](data)
}

// GetUser looks up a user's basic profile. GET /bot/v1/users/{user_id}
//
// Including a community also returns the community nickname, roles, and join
// time.
func (c *client) GetUser(ctx context.Context, params GetUserParams) (User, error) {
	if params.UserID.IsZero() {
		return User{}, &BuildError{Field: "user_id", Reason: "is required"}
	}
	query := url.Values{}
	if params.CommunityID != nil {
		query.Set("community_id", params.CommunityID.String())
	}
	path := fmt.Sprintf("/v1/users/%s", params.UserID)
	data, err := c.do(ctx, "get_user", http.MethodGet, path, query, nil, nil)
	if err != nil {
		return User{}, err
	}
	return decodeData[User](data)
}

// SetUserCard sets a user card. POST /bot/v1/users/{user_id}/cards
//
// Each user can have at most 5 cards in each community.
func (c *client) SetUserCard(ctx context.Context, params SetUserCardParams) error {
	if params.UserID.IsZero() {
		return &BuildError{Field: "user_id", Reason: "is required"}
	}
	if params.CommunityID.IsZero() {
		return &BuildError{Field: "community_id", Reason: "is required"}
	}
	body := map[string]any{
		"community_id": params.CommunityID.String(),
		"data":         params.Card,
	}
	if params.ProviderUserID != nil {
		body["provider_user_id"] = *params.ProviderUserID
	}
	path := fmt.Sprintf("/v1/users/%s/cards", params.UserID)
	_, err := c.do(ctx, "set_user_card", http.MethodPost, path, nil, body, setUserCardErrorKinds)
	return err
}

// DeleteUserCard deletes the bot's card for a user.
// DELETE /bot/v1/users/{user_id}/cards
func (c *client) DeleteUserCard(ctx context.Context, params DeleteUserCardParams) error {
	if params.UserID.IsZero() {
		return &BuildError{Field: "user_id", Reason: "is required"}
	}
	if params.CommunityID.IsZero() {
		return &BuildError{Field: "community_id", Reason: "is required"}
	}
	query := url.Values{}
	query.Set("community_id", params.CommunityID.String())
	path := fmt.Sprintf("/v1/users/%s/cards", params.UserID)
	_, err := c.do(ctx, "delete_user_card", http.MethodDelete, path, query, nil, deleteUserCardErrorKinds)
	return err
}
