/**
 * Send a Markdown message.
 *
 * TGG_BOT_TOKEN=xxx npx tsx examples/send_markdown.ts <channel_id>
 */
import { Client } from "@teamgaga/open-sdk";

// The dialect matches Discord: bold is only **text**, __text__ is underline,
// and a single newline is a line break.
const CONTENT = `## This week's event
**Signup deadline**: Friday 20:00
- Check in for points
- Invite a friend for an extra +50
> Details: <#123456>`;

const [channelId] = process.argv.slice(2);
if (process.argv.length !== 3 || channelId === undefined) {
  console.error("usage: send_markdown.ts <channel_id>");
  process.exit(1);
}

const client = Client.fromEnv();
const sent = await client.sendMarkdownMessage({
  channelId,
  title: "Event notice",
  content: CONTENT,
});
console.log(`sent message ${sent.messageId}`);
