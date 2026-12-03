package teamgaga

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"testing"
)

func TestGetMe(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodGet || r.URL.Path != "/api/bot/v1/me" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		if got := r.Header.Get("Authorization"); got != "Bot "+testToken {
			t.Errorf("Authorization = %q", got)
		}
		if got := r.Header.Get("User-Agent"); got != UserAgent {
			t.Errorf("User-Agent = %q", got)
		}
		writeSuccess(t, w, map[string]any{
			"bot_id":      "42",
			"name":        "helper",
			"permissions": "0",
		})
	})
	bot, err := client.GetMe(context.Background())
	if err != nil {
		t.Fatalf("GetMe: %v", err)
	}
	if bot.BotID != 42 || bot.Name != "helper" {
		t.Errorf("bot = %+v", bot)
	}
}

func TestGetUserQuery(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/api/bot/v1/users/7" {
			t.Errorf("path = %s", r.URL.Path)
		}
		if got := r.URL.Query().Get("community_id"); got != "99" {
			t.Errorf("community_id = %q", got)
		}
		writeSuccess(t, w, map[string]any{
			"user_id":  "7",
			"username": "alice",
			"nickname": "Alice",
		})
	})
	communityID := CommunityID(99)
	user, err := client.GetUser(context.Background(), GetUserParams{UserID: 7, CommunityID: &communityID})
	if err != nil {
		t.Fatalf("GetUser: %v", err)
	}
	if user.UserID != 7 || user.Username != "alice" {
		t.Errorf("user = %+v", user)
	}
}

func TestGetMemberCountMissingDataIsZero(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		writeSuccess(t, w, nil)
	})
	count, err := client.GetMemberCount(context.Background(), GetMemberCountParams{CommunityID: 1})
	if err != nil {
		t.Fatalf("GetMemberCount: %v", err)
	}
	if count != 0 {
		t.Errorf("count = %d, want 0", count)
	}
}

func TestListMembersQuery(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		query := r.URL.Query()
		if query.Get("after") != "3" || query.Get("limit") != "20" || query.Get("keyword") != "ali" {
			t.Errorf("query = %v", query)
		}
		if query.Has("page") {
			t.Errorf("page must be sent as `after`: %v", query)
		}
		writeSuccess(t, w, []any{
			map[string]any{"user_id": "7", "username": "alice", "nickname": "Alice"},
		})
	})
	page := uint32(3)
	limit := uint32(20)
	keyword := "ali"
	users, err := client.ListMembers(context.Background(), ListMembersParams{
		CommunityID: 1,
		Page:        &page,
		Limit:       &limit,
		Keyword:     &keyword,
	})
	if err != nil {
		t.Fatalf("ListMembers: %v", err)
	}
	if len(users) != 1 || users[0].UserID != 7 {
		t.Errorf("users = %+v", users)
	}
}

func TestListMembersRejectsPageZero(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		t.Error("the request should not be sent")
	})
	page := uint32(0)
	_, err := client.ListMembers(context.Background(), ListMembersParams{CommunityID: 1, Page: &page})
	var buildErr *BuildError
	if !errors.As(err, &buildErr) || buildErr.Field != "page" {
		t.Fatalf("error = %#v", err)
	}
}

func TestListRoleMembersLimit(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		t.Error("the request should not be sent")
	})
	tooLarge := uint32(MaxRoleMembersPage + 1)
	_, err := client.ListRoleMembers(context.Background(), ListRoleMembersParams{
		CommunityID: 1,
		RoleID:      2,
		Limit:       &tooLarge,
	})
	var buildErr *BuildError
	if !errors.As(err, &buildErr) || buildErr.Field != "limit" {
		t.Fatalf("error = %#v", err)
	}
}

func TestCreateLinkChannel(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost || r.URL.Path != "/api/bot/v1/communities/1/channels" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		body := decodeBody(t, r)
		if body["name"] != "docs" || body["link"] != "https://example.com/docs" {
			t.Errorf("body = %#v", body)
		}
		if body["parent_id"] != "5" {
			t.Errorf("parent_id = %v", body["parent_id"])
		}
		writeSuccess(t, w, map[string]any{"channel_id": "88"})
	})
	parent := ChannelID(5)
	created, err := client.CreateLinkChannel(context.Background(), CreateLinkChannelParams{
		CommunityID: 1,
		Name:        "  docs  ",
		Link:        " https://example.com/docs ",
		ParentID:    &parent,
	})
	if err != nil {
		t.Fatalf("CreateLinkChannel: %v", err)
	}
	if created.ChannelID != 88 {
		t.Errorf("channel = %+v", created)
	}
}

func TestCreateLinkChannelRejectsBadLink(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		t.Error("the request should not be sent")
	})
	_, err := client.CreateLinkChannel(context.Background(), CreateLinkChannelParams{
		CommunityID: 1,
		Name:        "docs",
		Link:        "ftp://example.com",
	})
	var buildErr *BuildError
	if !errors.As(err, &buildErr) || buildErr.Field != "link" {
		t.Fatalf("error = %#v", err)
	}
}

func TestListChannelsEmpty(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		writeSuccess(t, w, nil)
	})
	channels, err := client.ListChannels(context.Background(), ListChannelsParams{CommunityID: 1})
	if err != nil {
		t.Fatalf("ListChannels: %v", err)
	}
	if channels == nil || len(channels) != 0 {
		t.Errorf("channels = %#v, want an empty slice", channels)
	}
}

func decodeBody(t *testing.T, r *http.Request) map[string]any {
	t.Helper()
	var body map[string]any
	if err := json.NewDecoder(r.Body).Decode(&body); err != nil {
		t.Fatalf("decode body: %v", err)
	}
	return body
}
