package teamgaga

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/url"
	"strconv"
	"time"
)

// GetCommunityParams identifies a community.
type GetCommunityParams struct {
	CommunityID CommunityID
}

// GetMemberCountParams identifies a community.
type GetMemberCountParams struct {
	CommunityID CommunityID
}

// GetCommunityOwnerParams identifies a community.
type GetCommunityOwnerParams struct {
	CommunityID CommunityID
}

// ListMembersParams pages through the community member list.
type ListMembersParams struct {
	CommunityID CommunityID
	// Page is the 1-based page number. It is sent as the `after` query
	// parameter, but the server treats that value as a page number, not a user
	// ID cursor. Nil means the server default (page 1).
	Page *uint32
	// Limit is the page size. Nil means the server default.
	Limit *uint32
	// Keyword searches members by keyword.
	Keyword *string
}

// ListRolesParams identifies a community.
type ListRolesParams struct {
	CommunityID CommunityID
}

// ListRoleMembersParams pages through the members of a role.
type ListRoleMembersParams struct {
	CommunityID CommunityID
	RoleID      RoleID
	// After is the last member ID of the previous page. Nil starts at the first
	// page.
	After *UserID
	// Limit is the page size, at most [MaxRoleMembersPage].
	Limit *uint32
	// Keyword searches by keyword. With a keyword, paging is ignored and the
	// first 20 matches are returned.
	Keyword *string
}

// UpdateMemberRolesParams changes a member's roles.
type UpdateMemberRolesParams struct {
	CommunityID   CommunityID
	MemberID      UserID
	AddRoleIDs    []RoleID
	RemoveRoleIDs []RoleID
}

// UnbanMemberParams identifies a banned user.
type UnbanMemberParams struct {
	CommunityID CommunityID
	UserID      UserID
}

// MuteMemberParams mutes a member.
type MuteMemberParams struct {
	CommunityID CommunityID
	UserID      UserID
	// Duration is how long to mute. Precision is one second.
	Duration time.Duration
	// ChannelID mutes in one channel only. Nil mutes across the whole
	// community.
	ChannelID *ChannelID
}

// UnmuteMemberParams identifies a muted user.
type UnmuteMemberParams struct {
	CommunityID CommunityID
	UserID      UserID
}

// GetInviteCodeStatusParams identifies an invite code.
type GetInviteCodeStatusParams struct {
	Code string
}

var (
	listMembersErrorKinds = map[int]ServiceErrorKind{
		1010: ServiceKindSearchUnavailable,
	}
	updateMemberRolesErrorKinds = map[int]ServiceErrorKind{
		1200: ServiceKindPermissionDenied,
	}
	muteMemberErrorKinds = map[int]ServiceErrorKind{
		1200: ServiceKindPermissionDenied,
	}
	unmuteMemberErrorKinds = map[int]ServiceErrorKind{
		1200: ServiceKindPermissionDenied,
	}
)

const maxMuteSeconds int64 = 10 * 365 * 24 * 3600

// GetCommunity looks up basic community information.
// GET /bot/v1/communities/{community_id}
func (c *client) GetCommunity(ctx context.Context, params GetCommunityParams) (Community, error) {
	if params.CommunityID.IsZero() {
		return Community{}, &BuildError{Field: "community_id", Reason: "is required"}
	}
	path := fmt.Sprintf("/v1/communities/%s", params.CommunityID)
	data, err := c.do(ctx, "get_community", http.MethodGet, path, nil, nil, nil)
	if err != nil {
		return Community{}, err
	}
	return decodeData[Community](data)
}

// GetMemberCount looks up the community member count.
// GET /bot/v1/communities/{community_id}/members/count
//
// A community that does not exist returns 0, not an error.
func (c *client) GetMemberCount(ctx context.Context, params GetMemberCountParams) (uint64, error) {
	if params.CommunityID.IsZero() {
		return 0, &BuildError{Field: "community_id", Reason: "is required"}
	}
	path := fmt.Sprintf("/v1/communities/%s/members/count", params.CommunityID)
	data, err := c.do(ctx, "get_member_count", http.MethodGet, path, nil, nil, nil)
	if err != nil {
		return 0, err
	}
	if isEmptyData(data) {
		return 0, nil
	}
	var count int64
	if err := json.Unmarshal(data, &count); err != nil {
		return 0, &DecodeError{Reason: err.Error(), Body: truncateBody(data), Cause: err}
	}
	if count < 0 {
		count = 0
	}
	return uint64(count), nil
}

// GetCommunityOwner looks up the community owner.
// GET /bot/v1/communities/{community_id}/owner
func (c *client) GetCommunityOwner(ctx context.Context, params GetCommunityOwnerParams) (UserID, error) {
	if params.CommunityID.IsZero() {
		return 0, &BuildError{Field: "community_id", Reason: "is required"}
	}
	path := fmt.Sprintf("/v1/communities/%s/owner", params.CommunityID)
	data, err := c.do(ctx, "get_community_owner", http.MethodGet, path, nil, nil, nil)
	if err != nil {
		return 0, err
	}
	return decodeData[UserID](data)
}

// ListMembers lists community members, one page at a time.
// GET /bot/v1/communities/{community_id}/members
//
// A page shorter than the page size is the last page. Order is unstable.
func (c *client) ListMembers(ctx context.Context, params ListMembersParams) ([]User, error) {
	if params.CommunityID.IsZero() {
		return nil, &BuildError{Field: "community_id", Reason: "is required"}
	}
	if params.Page != nil && *params.Page == 0 {
		return nil, &BuildError{Field: "page", Reason: "pages start at 1"}
	}
	query := url.Values{}
	if params.Limit != nil {
		queryValue(query, "limit", uint64(*params.Limit))
	}
	if params.Page != nil {
		queryValue(query, "after", uint64(*params.Page))
	}
	if params.Keyword != nil {
		query.Set("keyword", *params.Keyword)
	}
	path := fmt.Sprintf("/v1/communities/%s/members", params.CommunityID)
	data, err := c.do(ctx, "list_members", http.MethodGet, path, query, nil, listMembersErrorKinds)
	if err != nil {
		return nil, err
	}
	return decodeList[User](data)
}

// ListRoles lists a community's roles.
// GET /bot/v1/communities/{community_id}/roles
func (c *client) ListRoles(ctx context.Context, params ListRolesParams) ([]Role, error) {
	if params.CommunityID.IsZero() {
		return nil, &BuildError{Field: "community_id", Reason: "is required"}
	}
	path := fmt.Sprintf("/v1/communities/%s/roles", params.CommunityID)
	data, err := c.do(ctx, "list_roles", http.MethodGet, path, nil, nil, nil)
	if err != nil {
		return nil, err
	}
	return decodeList[Role](data)
}

// ListRoleMembers lists the members of a role, one page at a time.
// GET /bot/v1/communities/{community_id}/roles/{role_id}/members
//
// Page by cursor: pass the last member ID of the previous page as After. Stop
// only on an empty page; a short page does not mean you are done.
func (c *client) ListRoleMembers(ctx context.Context, params ListRoleMembersParams) ([]User, error) {
	if params.CommunityID.IsZero() {
		return nil, &BuildError{Field: "community_id", Reason: "is required"}
	}
	if params.RoleID.IsZero() {
		return nil, &BuildError{Field: "role_id", Reason: "is required"}
	}
	if params.Limit != nil && *params.Limit > MaxRoleMembersPage {
		return nil, &BuildError{
			Field:  "limit",
			Reason: "at most " + strconv.Itoa(MaxRoleMembersPage),
		}
	}
	query := url.Values{}
	if params.Limit != nil {
		queryValue(query, "limit", uint64(*params.Limit))
	}
	if params.After != nil {
		query.Set("after", params.After.String())
	}
	if params.Keyword != nil {
		query.Set("keyword", *params.Keyword)
	}
	path := fmt.Sprintf("/v1/communities/%s/roles/%s/members", params.CommunityID, params.RoleID)
	data, err := c.do(ctx, "list_role_members", http.MethodGet, path, query, nil, nil)
	if err != nil {
		return nil, err
	}
	return decodeList[User](data)
}

// UpdateMemberRoles changes a member's roles. One call can add and remove at
// the same time. PATCH /bot/v1/communities/{community_id}/roles
func (c *client) UpdateMemberRoles(ctx context.Context, params UpdateMemberRolesParams) error {
	if params.CommunityID.IsZero() {
		return &BuildError{Field: "community_id", Reason: "is required"}
	}
	if params.MemberID.IsZero() {
		return &BuildError{Field: "member_id", Reason: "is required"}
	}
	if len(params.AddRoleIDs) == 0 && len(params.RemoveRoleIDs) == 0 {
		return &BuildError{Field: "add_role", Reason: "add or remove at least one role"}
	}
	body := map[string]any{"member_id": params.MemberID.String()}
	if len(params.AddRoleIDs) > 0 {
		body["add_role_ids"] = idsToStrings(params.AddRoleIDs)
	}
	if len(params.RemoveRoleIDs) > 0 {
		body["del_role_ids"] = idsToStrings(params.RemoveRoleIDs)
	}
	path := fmt.Sprintf("/v1/communities/%s/roles", params.CommunityID)
	_, err := c.do(ctx, "update_member_roles", http.MethodPatch, path, nil, body, updateMemberRolesErrorKinds)
	return err
}

// UnbanMember unbans a member.
// DELETE /bot/v1/communities/{community_id}/ban
func (c *client) UnbanMember(ctx context.Context, params UnbanMemberParams) error {
	if params.CommunityID.IsZero() {
		return &BuildError{Field: "community_id", Reason: "is required"}
	}
	if params.UserID.IsZero() {
		return &BuildError{Field: "user_id", Reason: "is required"}
	}
	query := url.Values{}
	query.Set("user_id", params.UserID.String())
	path := fmt.Sprintf("/v1/communities/%s/ban", params.CommunityID)
	_, err := c.do(ctx, "unban_member", http.MethodDelete, path, query, nil, nil)
	return err
}

// MuteMember mutes a member.
// POST /bot/v1/communities/{community_id}/members/{user_id}/mute
func (c *client) MuteMember(ctx context.Context, params MuteMemberParams) error {
	if params.CommunityID.IsZero() {
		return &BuildError{Field: "community_id", Reason: "is required"}
	}
	if params.UserID.IsZero() {
		return &BuildError{Field: "user_id", Reason: "is required"}
	}
	seconds := int64(params.Duration / time.Second)
	if seconds <= 0 || seconds > maxMuteSeconds {
		return &BuildError{Field: "duration", Reason: "must be between 1 second and 10 years"}
	}
	body := map[string]any{"mute_time": seconds}
	if params.ChannelID != nil {
		body["channel_id"] = params.ChannelID.String()
	}
	path := fmt.Sprintf("/v1/communities/%s/members/%s/mute", params.CommunityID, params.UserID)
	_, err := c.do(ctx, "mute_member", http.MethodPost, path, nil, body, muteMemberErrorKinds)
	return err
}

// UnmuteMember removes a mute.
// DELETE /bot/v1/communities/{community_id}/members/{user_id}/mute
func (c *client) UnmuteMember(ctx context.Context, params UnmuteMemberParams) error {
	if params.CommunityID.IsZero() {
		return &BuildError{Field: "community_id", Reason: "is required"}
	}
	if params.UserID.IsZero() {
		return &BuildError{Field: "user_id", Reason: "is required"}
	}
	path := fmt.Sprintf("/v1/communities/%s/members/%s/mute", params.CommunityID, params.UserID)
	_, err := c.do(ctx, "unmute_member", http.MethodDelete, path, nil, nil, unmuteMemberErrorKinds)
	return err
}

// GetInviteCodeStatus looks up an invite code's state.
// GET /bot/v1/invite-codes/{code}
func (c *client) GetInviteCodeStatus(ctx context.Context, params GetInviteCodeStatusParams) (InviteCodeStatus, error) {
	if !validInviteCode(params.Code) {
		return InviteCodeStatus{}, &BuildError{
			Field:  "code",
			Reason: "only letters, digits, `-` and `_`, at most 64",
		}
	}
	path := "/v1/invite-codes/" + url.PathEscape(params.Code)
	data, err := c.do(ctx, "get_invite_code_status", http.MethodGet, path, nil, nil, nil)
	if err != nil {
		return InviteCodeStatus{}, err
	}
	return decodeData[InviteCodeStatus](data)
}

func validInviteCode(code string) bool {
	if len(code) == 0 || len(code) > 64 {
		return false
	}
	for i := 0; i < len(code); i++ {
		ch := code[i]
		letter := ch >= 'a' && ch <= 'z' || ch >= 'A' && ch <= 'Z'
		digit := ch >= '0' && ch <= '9'
		if !letter && !digit && ch != '-' && ch != '_' {
			return false
		}
	}
	return true
}
