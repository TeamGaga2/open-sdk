//! 斜杠命令：安装（覆盖式）、修改、删除。
//!
//! 命令接口的路径里带应用 ID，它与 Bot ID 相同，可以从 [`Client::get_me`] 拿到，
//! 传入的值必须是当前 Token 对应的 Bot，否则服务端返回无权限。

use super::{invalid, required};
use crate::client::{ApiRequest, Ignored};
use crate::error::{service_error, SdkError};
use crate::id::{BotId, CommandId};
use crate::model::Command;
use crate::Client;

/// 一个 Bot 最多安装的命令数。
pub const MAX_COMMANDS: usize = 25;

impl Client {
    /// 安装命令，**覆盖式**：本次传入的命令集合替换 Bot 现有的全部命令。
    /// `PUT /bot/v1/apps/{bot_id}/commands`
    ///
    /// 命令带上 [`Command::command_id`] 表示保留原命令，不带表示新增。
    /// 最多 [`MAX_COMMANDS`] 个，SDK 在本地校验。
    pub fn install_commands(&self) -> InstallCommands {
        InstallCommands {
            client: self.clone(),
            bot_id: None,
            commands: Vec::new(),
        }
    }

    /// 修改一个已有命令。`PATCH /bot/v1/apps/{bot_id}/commands`
    pub fn update_command(&self) -> UpdateCommand {
        UpdateCommand {
            client: self.clone(),
            bot_id: None,
            command_id: None,
            command: None,
        }
    }

    /// 删除一个命令。`DELETE /bot/v1/apps/{bot_id}/commands/{command_id}`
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
        /// 当前 Bot 的 ID，必填。见 [`Client::get_me`]。
        pub fn bot_id(mut self, bot_id: impl Into<BotId>) -> Self {
            self.bot_id = Some(bot_id.into());
            self
        }
    };
}

// ---------------------------------------------------------------------------

/// [`Client::install_commands`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct InstallCommands {
    client: Client,
    bot_id: Option<BotId>,
    commands: Vec<Command>,
}

service_error! {
    /// [`Client::install_commands`] 的错误。
    InstallCommandsError {
        /// 命令定义不合法，例如重名、类型与选项不匹配。
        InvalidCommand = 1003 => "invalid command definition",
        /// `bot_id` 不是当前 Token 对应的 Bot。
        PermissionDenied = 1200 => "bot_id does not belong to this bot token",
    }
}

impl InstallCommands {
    bot_id_setter!();

    /// 追加一个命令。
    pub fn command(mut self, command: Command) -> Self {
        self.commands.push(command);
        self
    }

    /// 追加多个命令。
    pub fn commands(mut self, commands: impl IntoIterator<Item = Command>) -> Self {
        self.commands.extend(commands);
        self
    }

    /// 发送请求。传入空集合会清空 Bot 的全部命令。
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

/// [`Client::update_command`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct UpdateCommand {
    client: Client,
    bot_id: Option<BotId>,
    command_id: Option<CommandId>,
    command: Option<Command>,
}

service_error! {
    /// [`Client::update_command`] 的错误。
    UpdateCommandError {
        /// 命令不存在。
        CommandNotFound = 1002 => "command not found",
        /// 命令定义不合法。
        InvalidCommand = 1003 => "invalid command definition",
        /// `bot_id` 不是当前 Token 对应的 Bot。
        PermissionDenied = 1200 => "bot_id does not belong to this bot token",
    }
}

impl UpdateCommand {
    bot_id_setter!();

    /// 要修改的命令，必填。
    pub fn command_id(mut self, command_id: impl Into<CommandId>) -> Self {
        self.command_id = Some(command_id.into());
        self
    }

    /// 新的命令定义，必填。
    pub fn command(mut self, command: Command) -> Self {
        self.command = Some(command);
        self
    }

    /// 发送请求。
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

/// [`Client::delete_command`] 的请求构造器。
#[derive(Debug, Clone)]
#[must_use = "call `.send().await` to execute the request"]
pub struct DeleteCommand {
    client: Client,
    bot_id: Option<BotId>,
    command_id: Option<CommandId>,
}

service_error! {
    /// [`Client::delete_command`] 的错误。
    DeleteCommandError {
        /// 命令不存在。
        CommandNotFound = 1002 => "command not found",
        /// `bot_id` 不是当前 Token 对应的 Bot。
        PermissionDenied = 1200 => "bot_id does not belong to this bot token",
    }
}

impl DeleteCommand {
    bot_id_setter!();

    /// 要删除的命令，必填。
    pub fn command_id(mut self, command_id: impl Into<CommandId>) -> Self {
        self.command_id = Some(command_id.into());
        self
    }

    /// 发送请求。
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
