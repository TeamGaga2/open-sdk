/**
 * A bot that replies automatically when it receives a message.
 *
 * TGG_BOT_TOKEN=xxx npx tsx examples/echo_bot.ts
 */
import { Client, PushFilter, type PushMessage, SdkError } from "@teamgaga/open-sdk";

async function reply(client: Client, message: PushMessage, content: string): Promise<void> {
  try {
    await client.sendMessage({
      channelId: message.channelId,
      content: `echo: ${content}`,
      quote: message.messageId,
    });
  } catch (err) {
    if (!(err instanceof SdkError)) throw err;
    console.log(`reply failed: ${err.message}`);
  }
}

// Create one Client for the whole process and reuse it everywhere.
const client = Client.fromEnv();
const me = await client.getMe();
console.log(`logged in as ${me.name} (${me.botId})`);

const stream = client.push({ filter: PushFilter.Messages });
await stream.connect();
process.once("SIGINT", () => void stream.close());

for await (const event of stream) {
  switch (event.type) {
    case "message": {
      // Do not reply to this bot (or any other bot), or the replies loop forever. A bot's user
      // ID is its bot ID.
      if (event.author?.bot || (event.userId as string) === me.botId || !event.content) break;
      // Reply without awaiting, so the push connection keeps being read.
      void reply(client, event, event.content);
      break;
    }
    case "reconnecting":
      console.log(
        `connection lost (${event.reason}), reconnect #${event.attempt} in ${(event.delayMs / 1000).toFixed(1)}s`,
      );
      break;
    case "reconnected":
      console.log("reconnected");
      break;
    default:
      break;
  }
}
