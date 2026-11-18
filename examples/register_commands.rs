//! Register slash commands and handle the events fired when a user runs one.
//!
//! ```sh
//! TGG_BOT_TOKEN=xxx cargo run --example register_commands
//! ```

use teamgaga_bot::model::{Command, CommandOption, CommandOptionType, CommandType};
use teamgaga_bot::push::{Event, PushFilter};
use teamgaga_bot::Client;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::from_env()?;
    // Command API paths include the application ID, which is the bot ID.
    let me = client.get_me().send().await?;

    // Full replace: the commands given here become the bot's entire command set.
    client
        .install_commands()
        .bot_id(me.bot_id)
        .command(
            Command::new("roll", CommandType::ApplicationCommand)
                .description("Roll a die")
                .option(
                    CommandOption::new("sides", CommandOptionType::Integer)
                        .description("Number of sides")
                        .choice("Six-sided", 6i64)
                        .choice("Twenty-sided", 20i64),
                ),
        )
        .send()
        .await?;
    println!("commands installed");

    let mut stream = client.push().filter(PushFilter::Events).connect().await?;
    while let Some(item) = stream.next().await {
        if let Event::InteractionCreate(interaction) = item? {
            // The shape of `data` depends on the command. This example only prints it.
            println!(
                "user {:?} in channel {:?} ran a command: {}",
                interaction.user_id, interaction.channel_id, interaction.data
            );
        }
    }
    Ok(())
}
