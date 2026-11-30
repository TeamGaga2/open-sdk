//! Slash commands: install (full replace), update, and delete.
//!
//! Command API paths include the application ID, which is the same as the bot ID.
//! Get it from [`Client::get_me`]. The value must be the bot that owns the current
//! token, or the server returns permission denied.

use super::{invalid, required};
use crate::client::{ApiRequest, Ignored};
use crate::error::{service_error, SdkError};
use crate::id::{BotId, CommandId};
use crate::model::Command;
use crate::Client;

/// The most commands one bot can install.
pub const MAX_COMMANDS: usize = 25;

impl Client {
    /// Install commands, as a **full replace**: the set you pass replaces every command the bot currently has.
    /// `PUT /bot/v1/apps/{bot_id}/commands`
    ///
    /// A command that includes [`Command::command_id`] keeps the existing command; one without it is new.
    /// At most [`MAX_COMMANDS`] commands. The SDK checks this locally.
    pub fn install_commands(&self) -> InstallCommands {
        InstallCommands {
            client: self.clone(),
            bot_id: None,
            commands: Vec::new(),
        }
    }

    /// Update an existing command. `PATCH /bot/v1/apps/{bot_id}/commands`
    pub fn update_command(&self) -> UpdateCommand {
        UpdateCommand {
            client: self.clone(),
            bot_id: None,
            command_id: None,
            command: None,
        }
    }

    /// Delete a command. `DELETE /bot/v1/apps/{bot_id}/commands/{command_id}`
    pub fn delete_command(&self) -> DeleteCommand {
        DeleteCommand {
            client: self.clone(),
            bot_id: None,
            command_id: None,
        }
    }
}

macro_rules! bot_id_setter {
    () => {
        /// ID of the current bot. Required. See [`Client::get_me`].
        pub fn bot_id(mut self, bot_id: impl Into<BotId>) -> Self {
            self.bot_id = Some(bot_id.into());
            self
        }
    };
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::install_commands`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct InstallCommands {
    client: Client,
    bot_id: Option<BotId>,
    commands: Vec<Command>,
}

service_error! {
    /// Errors for [`Client::install_commands`].
    InstallCommandsError {
        /// The command definition is invalid, for example a duplicate name or a type that does not match its options.
        InvalidCommand = 1003 => "invalid command definition",
        /// `bot_id` is not the bot that owns the current token.
        PermissionDenied = 1200 => "bot_id does not belong to this bot token",
    }
}

impl InstallCommands {
    bot_id_setter!();

    /// Append one command.
    pub fn command(mut self, command: Command) -> Self {
        self.commands.push(command);
        self
    }

    /// Append several commands.
    pub fn commands(mut self, commands: impl IntoIterator<Item = Command>) -> Self {
        self.commands.extend(commands);
        self
    }

    /// Send the request. An empty set clears every command on the bot.
    pub async fn send(self) -> Result<(), SdkError<InstallCommandsError>> {
        let bot_id = required(self.bot_id, "bot_id")?;
        if self.commands.len() > MAX_COMMANDS {
            return Err(invalid("commands", format!("at most {MAX_COMMANDS} commands")).into());
        }
        for command in &self.commands {
            command
                .validate()
                .map_err(|reason| invalid("commands", reason))?;
        }
        let body = self.commands.iter().map(Command::to_json).collect();
        self.client
            .call::<Ignored, _>(ApiRequest::put(format!("/v1/apps/{bot_id}/commands")).json(body))
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::update_command`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct UpdateCommand {
    client: Client,
    bot_id: Option<BotId>,
    command_id: Option<CommandId>,
    command: Option<Command>,
}

service_error! {
    /// Errors for [`Client::update_command`].
    UpdateCommandError {
        /// The command does not exist.
        CommandNotFound = 1002 => "command not found",
        /// The command definition is invalid.
        InvalidCommand = 1003 => "invalid command definition",
        /// `bot_id` is not the bot that owns the current token.
        PermissionDenied = 1200 => "bot_id does not belong to this bot token",
    }
}

impl UpdateCommand {
    bot_id_setter!();

    /// The command to update. Required.
    pub fn command_id(mut self, command_id: impl Into<CommandId>) -> Self {
        self.command_id = Some(command_id.into());
        self
    }

    /// The new command definition. Required.
    pub fn command(mut self, command: Command) -> Self {
        self.command = Some(command);
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<(), SdkError<UpdateCommandError>> {
        let bot_id = required(self.bot_id, "bot_id")?;
        let command_id = required(self.command_id, "command_id")?;
        let mut command = required(self.command, "command")?;
        command
            .validate()
            .map_err(|reason| invalid("command", reason))?;
        command.command_id = Some(command_id);
        self.client
            .call::<Ignored, _>(
                ApiRequest::patch(format!("/v1/apps/{bot_id}/commands")).json(command.to_json()),
            )
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------

/// Request builder for [`Client::delete_command`].
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct DeleteCommand {
    client: Client,
    bot_id: Option<BotId>,
    command_id: Option<CommandId>,
}

service_error! {
    /// Errors for [`Client::delete_command`].
    DeleteCommandError {
        /// The command does not exist.
        CommandNotFound = 1002 => "command not found",
        /// `bot_id` is not the bot that owns the current token.
        PermissionDenied = 1200 => "bot_id does not belong to this bot token",
    }
}

impl DeleteCommand {
    bot_id_setter!();

    /// The command to delete. Required.
    pub fn command_id(mut self, command_id: impl Into<CommandId>) -> Self {
        self.command_id = Some(command_id.into());
        self
    }

    /// Send the request.
    pub async fn send(self) -> Result<(), SdkError<DeleteCommandError>> {
        let bot_id = required(self.bot_id, "bot_id")?;
        let command_id = required(self.command_id, "command_id")?;
        self.client
            .call::<Ignored, _>(ApiRequest::delete(format!(
                "/v1/apps/{bot_id}/commands/{command_id}"
            )))
            .await?;
        Ok(())
    }
}
