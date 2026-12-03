package teamgaga

import (
	"context"
	"fmt"
	"net/http"
)

// InstallCommandsParams installs commands as a full replace.
type InstallCommandsParams struct {
	BotID    BotID
	Commands []Command
}

// UpdateCommandParams updates one command.
type UpdateCommandParams struct {
	BotID     BotID
	CommandID CommandID
	Command   Command
}

// DeleteCommandParams deletes one command.
type DeleteCommandParams struct {
	BotID     BotID
	CommandID CommandID
}

var (
	installCommandsErrorKinds = map[int]ServiceErrorKind{
		1003: ServiceKindInvalidCommand,
		1200: ServiceKindPermissionDenied,
	}
	updateCommandErrorKinds = map[int]ServiceErrorKind{
		1002: ServiceKindCommandNotFound,
		1003: ServiceKindInvalidCommand,
		1200: ServiceKindPermissionDenied,
	}
	deleteCommandErrorKinds = map[int]ServiceErrorKind{
		1002: ServiceKindCommandNotFound,
		1200: ServiceKindPermissionDenied,
	}
)

// InstallCommands replaces every command the bot has.
// PUT /bot/v1/apps/{bot_id}/commands
//
// A command that includes CommandID keeps the existing command; one without it
// is new. An empty set clears every command. At most [MaxCommands].
func (c *client) InstallCommands(ctx context.Context, params InstallCommandsParams) error {
	if params.BotID.IsZero() {
		return &BuildError{Field: "bot_id", Reason: "is required"}
	}
	if len(params.Commands) > MaxCommands {
		return &BuildError{Field: "commands", Reason: fmt.Sprintf("at most %d commands", MaxCommands)}
	}
	body := make([]map[string]any, 0, len(params.Commands))
	for _, command := range params.Commands {
		if err := validateCommand(command); err != nil {
			return err
		}
		encoded, err := commandToJSON(command, nil)
		if err != nil {
			return err
		}
		body = append(body, encoded)
	}
	path := fmt.Sprintf("/v1/apps/%s/commands", params.BotID)
	_, err := c.do(ctx, "install_commands", http.MethodPut, path, nil, body, installCommandsErrorKinds)
	return err
}

// UpdateCommand updates an existing command.
// PATCH /bot/v1/apps/{bot_id}/commands
func (c *client) UpdateCommand(ctx context.Context, params UpdateCommandParams) error {
	if params.BotID.IsZero() {
		return &BuildError{Field: "bot_id", Reason: "is required"}
	}
	if params.CommandID.IsZero() {
		return &BuildError{Field: "command_id", Reason: "is required"}
	}
	if err := validateCommand(params.Command); err != nil {
		return err
	}
	body, err := commandToJSON(params.Command, &params.CommandID)
	if err != nil {
		return err
	}
	path := fmt.Sprintf("/v1/apps/%s/commands", params.BotID)
	_, err = c.do(ctx, "update_command", http.MethodPatch, path, nil, body, updateCommandErrorKinds)
	return err
}

// DeleteCommand deletes a command.
// DELETE /bot/v1/apps/{bot_id}/commands/{command_id}
func (c *client) DeleteCommand(ctx context.Context, params DeleteCommandParams) error {
	if params.BotID.IsZero() {
		return &BuildError{Field: "bot_id", Reason: "is required"}
	}
	if params.CommandID.IsZero() {
		return &BuildError{Field: "command_id", Reason: "is required"}
	}
	path := fmt.Sprintf("/v1/apps/%s/commands/%s", params.BotID, params.CommandID)
	_, err := c.do(ctx, "delete_command", http.MethodDelete, path, nil, nil, deleteCommandErrorKinds)
	return err
}
