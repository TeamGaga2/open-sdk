/**
 * Register slash commands and handle the events fired when a user runs one.
 *
 * TGG_BOT_TOKEN=xxx npx tsx examples/register_commands.ts
 */
import { Client, CommandOptionType, CommandType, PushFilter } from "@teamgaga/open-sdk";

const client = Client.fromEnv();
// Command API paths include the application ID, which is the bot ID.
const me = await client.getMe();

// Full replace: the commands given here become the bot's entire command set.
await client.installCommands({
  botId: me.botId,
  commands: [
    {
      name: "roll",
      commandType: CommandType.ApplicationCommand,
      description: "Roll a die",
      options: [
        {
          name: "sides",
          optionType: CommandOptionType.Integer,
          description: "Number of sides",
          choices: [
            { name: "Six-sided", value: 6 },
            { name: "Twenty-sided", value: 20 },
          ],
        },
      ],
    },
  ],
});
console.log("commands installed");

const stream = client.push({ filter: PushFilter.Events });
await stream.connect();
process.once("SIGINT", () => void stream.close());

for await (const event of stream) {
  if (event.type === "interactionCreate") {
    // The shape of `data` depends on the command. This example only prints it.
    console.log(`user ${event.userId} in channel ${event.channelId} ran a command:`, event.data);
  }
}
