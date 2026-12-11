package teamgaga

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"testing"
)

func TestInstallCommands(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPut || r.URL.Path != "/api/bot/v1/apps/1/commands" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		var body []map[string]any
		if err := json.NewDecoder(r.Body).Decode(&body); err != nil {
			t.Fatalf("decode body: %v", err)
		}
		if len(body) != 2 {
			t.Fatalf("commands = %#v", body)
		}
		if _, ok := body[0]["command_id"]; ok {
			t.Errorf("a new command should not have a command_id: %#v", body[0])
		}
		if body[1]["command_id"] != "9" {
			t.Errorf("command_id = %v", body[1]["command_id"])
		}
		if body[0]["name"] != "hello" || body[0]["type"] != float64(CommandTypeH5) {
			t.Errorf("command = %#v", body[0])
		}
		writeSuccess(t, w, nil)
	})
	existing := NewCommand("existing", CommandTypeH5)
	id := CommandID(9)
	existing.CommandID = &id
	err := client.InstallCommands(context.Background(), InstallCommandsParams{
		BotID:    1,
		Commands: []Command{NewCommand("hello", CommandTypeH5), existing},
	})
	if err != nil {
		t.Fatalf("InstallCommands: %v", err)
	}
}

func TestInstallCommandsRejectsTooMany(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		t.Error("the request should not be sent")
	})
	commands := make([]Command, MaxCommands+1)
	for i := range commands {
		commands[i] = NewCommand("cmd", CommandTypeH5)
	}
	err := client.InstallCommands(context.Background(), InstallCommandsParams{BotID: 1, Commands: commands})
	var buildErr *BuildError
	if !errors.As(err, &buildErr) || buildErr.Field != "commands" {
		t.Fatalf("error = %#v", err)
	}
}

func TestInstallCommandsClearsWithEmptySet(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		var body []map[string]any
		if err := json.NewDecoder(r.Body).Decode(&body); err != nil {
			t.Fatalf("decode body: %v", err)
		}
		if body == nil || len(body) != 0 {
			t.Errorf("body = %#v, want an empty array", body)
		}
		writeSuccess(t, w, nil)
	})
	if err := client.InstallCommands(context.Background(), InstallCommandsParams{BotID: 1}); err != nil {
		t.Fatalf("InstallCommands: %v", err)
	}
}

func TestUpdateCommand(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPatch || r.URL.Path != "/api/bot/v1/apps/1/commands" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		body := decodeBody(t, r)
		if body["command_id"] != "5" {
			t.Errorf("command_id = %v", body["command_id"])
		}
		if body["name"] != "hello" {
			t.Errorf("body = %#v", body)
		}
		writeSuccess(t, w, nil)
	})
	other := CommandID(99)
	command := NewCommand("hello", CommandTypeH5)
	command.CommandID = &other
	err := client.UpdateCommand(context.Background(), UpdateCommandParams{
		BotID:     1,
		CommandID: 5,
		Command:   command,
	})
	if err != nil {
		t.Fatalf("UpdateCommand: %v", err)
	}
}

func TestDeleteCommand(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodDelete || r.URL.Path != "/api/bot/v1/apps/1/commands/5" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		writeSuccess(t, w, nil)
	})
	if err := client.DeleteCommand(context.Background(), DeleteCommandParams{BotID: 1, CommandID: 5}); err != nil {
		t.Fatalf("DeleteCommand: %v", err)
	}
}

func TestCommandServiceError(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		writeEnvelope(w, http.StatusOK, 1002, "missing")
	})
	err := client.DeleteCommand(context.Background(), DeleteCommandParams{BotID: 1, CommandID: 5})
	var serviceErr *ServiceError
	if !errors.As(err, &serviceErr) || serviceErr.Kind != ServiceKindCommandNotFound {
		t.Fatalf("error = %#v", err)
	}
}
