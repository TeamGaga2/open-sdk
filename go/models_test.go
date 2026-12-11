package teamgaga

import (
	"encoding/json"
	"errors"
	"strings"
	"testing"
)

func TestBotUnmarshal(t *testing.T) {
	var bot Bot
	err := json.Unmarshal([]byte(`{
		"bot_id": "1001",
		"name": "helper",
		"username": "helper_bot",
		"permissions": "-1",
		"type": 2,
		"privacy_mode": 1,
		"created_at": 1700000000
	}`), &bot)
	if err != nil {
		t.Fatalf("unmarshal: %v", err)
	}
	if bot.BotID != 1001 || bot.Name != "helper" || bot.BotType != 2 || bot.PrivacyMode != 1 {
		t.Errorf("bot = %+v", bot)
	}
	if bot.Permissions.Uint64() != ^uint64(0) {
		t.Errorf("permissions = %d, want all bits set", bot.Permissions.Uint64())
	}

	var missing Bot
	if err := json.Unmarshal([]byte(`{"bot_id":"1","name":"x","permissions":"0"}`), &missing); err != nil {
		t.Fatalf("unmarshal minimal bot: %v", err)
	}
	if err := json.Unmarshal([]byte(`{"name":"x","permissions":"0"}`), &missing); err == nil {
		t.Error("expected an error for a missing bot_id")
	}
	if err := json.Unmarshal([]byte(`{"bot_id":"1","name":"x"}`), &missing); err == nil {
		t.Error("expected an error for missing permissions")
	}
}

func TestUserFlexibleFields(t *testing.T) {
	var user User
	err := json.Unmarshal([]byte(`{
		"user_id": 42,
		"username": "alice",
		"nickname": "Alice",
		"joined_at": "1700000000",
		"role_ids": ["7", 9],
		"community_joined_at": 1700000100,
		"bot": "1"
	}`), &user)
	if err != nil {
		t.Fatalf("unmarshal: %v", err)
	}
	if user.UserID != 42 || user.Username != "alice" || user.Nickname != "Alice" {
		t.Errorf("user = %+v", user)
	}
	if user.RegisteredAt == nil || *user.RegisteredAt != 1700000000 {
		t.Errorf("registered at = %v", user.RegisteredAt)
	}
	if user.CommunityJoinedAt == nil || *user.CommunityJoinedAt != 1700000100 {
		t.Errorf("community joined at = %v", user.CommunityJoinedAt)
	}
	if len(user.RoleIDs) != 2 || user.RoleIDs[0] != 7 || user.RoleIDs[1] != 9 {
		t.Errorf("role ids = %v", user.RoleIDs)
	}
	if user.IsBot == nil || !*user.IsBot {
		t.Errorf("is bot = %v", user.IsBot)
	}

	if err := json.Unmarshal([]byte(`{"user_id":1,"username":"a","nickname":"a","bot":2}`), &user); err == nil {
		t.Error("expected an error for an invalid bot flag")
	}
}

func TestRoleUnmarshal(t *testing.T) {
	var role Role
	err := json.Unmarshal([]byte(`{
		"community_id": "9",
		"role_id": "3",
		"name": "helper",
		"permissions": "0",
		"type": 4,
		"tags": "{\"bot_id\":123}"
	}`), &role)
	if err != nil {
		t.Fatalf("unmarshal: %v", err)
	}
	if role.RoleType != RoleTypeBot {
		t.Errorf("role type = %d, want %d", role.RoleType, RoleTypeBot)
	}
	if role.Tags == nil || *role.Tags != `{"bot_id":123}` {
		t.Errorf("tags = %v", role.Tags)
	}

	var plain Role
	err = json.Unmarshal([]byte(`{
		"community_id": "9",
		"role_id": "4",
		"name": "member",
		"permissions": "0",
		"type": 0,
		"tags": null
	}`), &plain)
	if err != nil {
		t.Fatalf("unmarshal: %v", err)
	}
	if plain.Tags != nil {
		t.Errorf("tags = %v, want nil", plain.Tags)
	}
}

func TestPermissionsParsing(t *testing.T) {
	tests := []struct {
		input string
		want  uint64
	}{
		{`"0"`, 0},
		{`1`, 1},
		{`"18446744073709551615"`, ^uint64(0)},
		{`-2`, ^uint64(1)},
	}
	for _, test := range tests {
		var permissions Permissions
		if err := json.Unmarshal([]byte(test.input), &permissions); err != nil {
			t.Fatalf("unmarshal %s: %v", test.input, err)
		}
		if permissions.Uint64() != test.want {
			t.Errorf("unmarshal %s = %d, want %d", test.input, permissions.Uint64(), test.want)
		}
	}
	for _, input := range []string{`null`, `""`, `"abc"`, `1.5`} {
		var permissions Permissions
		if err := json.Unmarshal([]byte(input), &permissions); err == nil {
			t.Errorf("unmarshal %s unexpectedly succeeded", input)
		}
	}
}

func TestAttachmentJSON(t *testing.T) {
	contentType := "image/png"
	width := uint32(640)
	attachment := NewAttachment("cat.png", "https://example.com/cat.png", 2048)
	attachment.ContentType = &contentType
	attachment.Width = &width

	encoded, err := json.Marshal(attachment)
	if err != nil {
		t.Fatalf("marshal: %v", err)
	}
	for _, fragment := range []string{`"filename":"cat.png"`, `"size":2048`, `"content_type":"image/png"`, `"width":640`} {
		if !strings.Contains(string(encoded), fragment) {
			t.Errorf("attachment JSON %s is missing %s", encoded, fragment)
		}
	}
	if strings.Contains(string(encoded), "height") {
		t.Errorf("attachment JSON should omit empty optional fields: %s", encoded)
	}

	var decoded Attachment
	if err := json.Unmarshal(encoded, &decoded); err != nil {
		t.Fatalf("unmarshal: %v", err)
	}
	if decoded.Filename != "cat.png" || decoded.Size != 2048 || decoded.ContentType == nil || *decoded.ContentType != contentType {
		t.Errorf("decoded = %+v", decoded)
	}

	var missing Attachment
	if err := json.Unmarshal([]byte(`{"filename":"a"}`), &missing); err == nil {
		t.Error("expected an error for missing required fields")
	}
}

func TestUserCardJSON(t *testing.T) {
	lower := "second line"
	card := NewUserCard("first line")
	card.Lower = &lower
	card.Image = new(UserCardImage)
	card.Image.URL = "https://example.com/avatar.png"
	card.Secondary = []UserCardLine{{Upper: "k", Lower: "v"}}

	encoded, err := json.Marshal(card)
	if err != nil {
		t.Fatalf("marshal: %v", err)
	}
	want := `{"primary":{"upper":"first line","lower":"second line","image":{"url":"https://example.com/avatar.png","file_name":"","content_type":"","size":0,"width":0,"height":0}},"secondary":[{"upper":"k","lower":"v"}]}`
	if string(encoded) != want {
		t.Errorf("card JSON =\n%s\nwant\n%s", encoded, want)
	}

	empty := NewUserCard("only")
	encoded, err = json.Marshal(empty)
	if err != nil {
		t.Fatalf("marshal empty card: %v", err)
	}
	if !strings.Contains(string(encoded), `"secondary":[]`) {
		t.Errorf("secondary should serialize as an empty array: %s", encoded)
	}
}

func TestCommandValidation(t *testing.T) {
	command := NewCommand("hello", CommandTypeApplicationCommand)
	command.Options = []CommandOption{
		func() CommandOption {
			option := NewCommandOption("count", CommandOptionTypeInteger)
			option.Choices = []CommandChoice{NewCommandChoice("one", 1)}
			return option
		}(),
	}
	if err := ValidateCommand(command); err != nil {
		t.Fatalf("valid command rejected: %v", err)
	}

	noName := NewCommand("   ", CommandTypeH5)
	if err := ValidateCommand(noName); err == nil {
		t.Error("expected an empty name to be rejected")
	}

	withOptions := NewCommand("open", CommandTypeH5)
	withOptions.Options = []CommandOption{NewCommandOption("x", CommandOptionTypeString)}
	if err := ValidateCommand(withOptions); err == nil {
		t.Error("expected options on a non-application command to be rejected")
	}

	badChoice := NewCommand("open", CommandTypeApplicationCommand)
	badChoice.Options = []CommandOption{NewCommandOption("x", CommandOptionTypeBoolean)}
	badChoice.Options[0].Choices = []CommandChoice{NewCommandChoice("one", 1)}
	if err := ValidateCommand(badChoice); err == nil {
		t.Error("expected a mismatched choice type to be rejected")
	}

	var buildErr *BuildError
	if err := ValidateCommand(noName); !errors.As(err, &buildErr) {
		t.Errorf("validation error = %T, want *BuildError", err)
	}
}

func TestCommandToJSON(t *testing.T) {
	description := "says hello"
	display := DisplayModeCommonly
	pin := int64(1700000000)
	command := NewCommand("hello", CommandTypeApplicationCommand)
	command.Description = &description
	command.DisplayMode = &display
	command.Pin = &pin
	command.Content = map[string]any{"url": "https://example.com"}
	command.Options = []CommandOption{NewCommandOption("name", CommandOptionTypeString)}

	id := CommandID(55)
	body, err := commandToJSON(command, &id)
	if err != nil {
		t.Fatalf("commandToJSON: %v", err)
	}
	if body["command_id"] != "55" {
		t.Errorf("command_id = %v", body["command_id"])
	}
	if body["visible_level"] != int(VisibleLevelAll) || body["type"] != int(CommandTypeApplicationCommand) {
		t.Errorf("levels/types = %v/%v", body["visible_level"], body["type"])
	}
	if body["display_mode"] != int(DisplayModeCommonly) || body["pin"] != pin {
		t.Errorf("display mode/pin = %v/%v", body["display_mode"], body["pin"])
	}
	options, ok := body["options"].([]map[string]any)
	if !ok || len(options) != 1 || options[0]["type"] != int(CommandOptionTypeString) {
		t.Errorf("options = %#v", body["options"])
	}
}
