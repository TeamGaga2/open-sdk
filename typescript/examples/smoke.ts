/**
 * Call every API against a real environment. Parameters are in `smoke.env.example` at the
 * repository root. Run it with `scripts/smoke.sh typescript`.
 *
 * Each step prints PASS / FAIL / SKIP, then a summary. The exit code is 1 when any step fails.
 * A "reachable" step only checks routing, auth, and parsing: success or that API's own service
 * error both pass. Shared errors (auth, rate limit, network, decode failure) fail the step.
 */
import { inspect } from "node:util";
import {
  attachmentFromImageBytes,
  Client,
  CommandType,
  PushError,
  type PushEvent,
  PushFilter,
  type PushStream,
  SdkError,
  ServiceError,
} from "@teamgaga/open-sdk";
import sharp from "sharp";

function short(value: unknown): string {
  const text = inspect(value, { breakLength: Number.POSITIVE_INFINITY, depth: 4 });
  return text.length <= 160 ? text : `${text.slice(0, 160)}…`;
}

class Report {
  passed = 0;
  failed = 0;
  skipped = 0;

  /** Must succeed. */
  async ok<T>(step: string, call: () => Promise<T>): Promise<T | undefined> {
    try {
      const value = await call();
      this.passed++;
      console.log(`PASS ${step}: ${short(value)}`);
      return value;
    } catch (err) {
      if (!(err instanceof SdkError)) throw err;
      this.failed++;
      console.log(`FAIL ${step}: ${err.name}: ${err.message}`);
      return undefined;
    }
  }

  /** Success, or this API's own service error, both count as reachable. */
  async reachable(step: string, call: () => Promise<unknown>): Promise<void> {
    try {
      const value = await call();
      this.passed++;
      console.log(`PASS ${step}: ${short(value)}`);
    } catch (err) {
      if (err instanceof ServiceError) {
        this.passed++;
        console.log(`PASS ${step}: service error ${err.message} (API is reachable)`);
      } else if (err instanceof SdkError) {
        this.failed++;
        console.log(`FAIL ${step}: ${err.name}: ${err.message}`);
      } else {
        throw err;
      }
    }
  }

  skip(step: string, why: string): void {
    this.skipped++;
    console.log(`SKIP ${step}: ${why}`);
  }
}

function envId(name: string): string | undefined {
  const raw = (process.env[name] ?? "").trim();
  if (raw === "") return undefined;
  if (!/^\d+$/.test(raw)) {
    console.error(`${name}=${raw} is not a number; treating it as unset`);
    return undefined;
  }
  return raw;
}

function envFlag(name: string): boolean {
  return (process.env[name] ?? "").trim() === "1";
}

/** Read the stream for `seconds`, then close it. Rejects if the stream ends on its own. */
async function collect(stream: PushStream, seconds: number): Promise<PushEvent[]> {
  const events: PushEvent[] = [];
  let timedOut = false;
  const timer = setTimeout(() => {
    timedOut = true;
    void stream.close();
  }, seconds * 1000);
  try {
    for await (const event of stream) {
      console.log(`     push received: ${short(event)}`);
      events.push(event);
    }
  } finally {
    clearTimeout(timer);
  }
  if (!timedOut) throw new Error("push stream ended unexpectedly");
  return events;
}

async function main(): Promise<number> {
  const community = envId("TGG_COMMUNITY_ID");
  const channel = envId("TGG_CHANNEL_ID");
  const user = envId("TGG_USER_ID");
  const role = envId("TGG_ROLE_ID");
  const cardMessage = envId("TGG_CARD_MESSAGE_ID");
  const circle = envId("TGG_CIRCLE_ID");
  const pushWait = Number(envId("TGG_SMOKE_PUSH_WAIT") ?? 60) || 60;
  const r = new Report();

  const client = Client.fromEnv();

  // ---- Bot ----
  const me = await r.ok("getMe", () => client.getMe());
  if (me === undefined) {
    console.log("\ngetMe failed. The token or the service URL is wrong. Later steps will not run.");
    return 1;
  }

  // ---- Push: connect first so messages and events from later steps can be received ----
  const stream = client.push({ filter: PushFilter.All });
  let pushTask: Promise<PushEvent[]> | undefined;
  try {
    await stream.connect();
    r.passed++;
    console.log(`PASS push.connect: connected, collecting events for the next ${pushWait} seconds`);
    console.log("     (you can send a message by hand in the test channel to confirm it arrives)");
    pushTask = collect(stream, pushWait);
    // Handled below; keep an early rejection from being reported as unhandled.
    pushTask.catch(() => {});
  } catch (err) {
    if (!(err instanceof PushError)) throw err;
    r.failed++;
    console.log(`FAIL push.connect: ${err.message}`);
  }

  // ---- Community ----
  if (community !== undefined) {
    const communityId = community;
    await r.ok("getCommunity", () => client.getCommunity({ communityId }));
    await r.ok("getMemberCount", () => client.getMemberCount({ communityId }));
    await r.ok("getCommunityOwner", () => client.getCommunityOwner({ communityId }));
    await r.ok("listMembers", () => client.listMembers({ communityId, page: 1, limit: 5 }));
    await r.ok("listRoles", () => client.listRoles({ communityId }));
    await r.ok("listChannels", () => client.listChannels({ communityId }));
    if (role !== undefined) {
      await r.ok("listRoleMembers", () =>
        client.listRoleMembers({ communityId, roleId: role, limit: 5 }),
      );
    } else {
      r.skip("listRoleMembers", "TGG_ROLE_ID is unset");
    }
  } else {
    for (const step of [
      "getCommunity",
      "getMemberCount",
      "getCommunityOwner",
      "listMembers",
      "listRoles",
      "listChannels",
      "listRoleMembers",
    ]) {
      r.skip(step, "TGG_COMMUNITY_ID is unset");
    }
  }

  const code = (process.env.TGG_INVITE_CODE ?? "").trim() || "sdksmoke0";
  await r.reachable("getInviteCodeStatus", () => client.getInviteCodeStatus({ code }));

  // ---- Messages ----
  if (channel !== undefined) {
    const channelId = channel;
    const sent = await r.ok("sendMessage", () =>
      client.sendMessage({
        channelId,
        content: "SDK smoke test: text message (retracted shortly)",
        allowUserReactions: true,
      }),
    );
    if (sent !== undefined) {
      const messageId = sent.messageId;
      await r.ok("getMessage", () => client.getMessage({ channelId, messageId }));
      await r.ok("editMessage", () =>
        client.editMessage({
          channelId,
          messageId,
          content: "SDK smoke test: text message (edited, retracted shortly)",
        }),
      );
      // Slots are recorded per message and member, for any message type. This text message is
      // used when no card message was given. The server rejects a message that already has
      // reactions, so this runs before setReaction.
      if (user !== undefined) {
        await r.ok("setMessageSlots", () =>
          client.setMessageSlots({
            channelId,
            messageId: cardMessage ?? messageId,
            memberId: user,
            slots: ["x_1"],
          }),
        );
      } else {
        r.skip("setMessageSlots", "TGG_USER_ID is unset");
      }
      await r.ok("setReaction", () => client.setReaction({ channelId, messageId, name: "👍" }));
      await r.ok("retractMessage", () => client.retractMessage({ channelId, messageId }));
    } else {
      for (const step of [
        "getMessage",
        "editMessage",
        "setReaction",
        "setMessageSlots",
        "retractMessage",
      ]) {
        r.skip(step, "sendMessage failed");
      }
    }

    const md = await r.ok("sendMarkdownMessage", () =>
      client.sendMarkdownMessage({
        channelId,
        title: "SDK smoke test",
        content: "**Markdown** message (retracted shortly)",
      }),
    );
    if (md !== undefined) {
      await r.ok("retractMessage(markdown)", () =>
        client.retractMessage({ channelId, messageId: md.messageId }),
      );
    }

    const out = await r.ok("batchSendMessage", () =>
      client.batchSendMessage({
        channelIds: [channelId],
        content: "SDK smoke test: batch send (this API returns no message ID; delete it by hand)",
      }),
    );
    if (out !== undefined && out.failedChannelIds.length > 0) {
      r.passed--;
      r.failed++;
      console.log(`FAIL batchSendMessage: channel send failed ${out.failedChannelIds.join(", ")}`);
    }
  } else {
    for (const step of [
      "sendMessage",
      "getMessage",
      "editMessage",
      "setReaction",
      "retractMessage",
      "sendMarkdownMessage",
      "batchSendMessage",
      "setMessageSlots",
    ]) {
      r.skip(step, "TGG_CHANNEL_ID is unset");
    }
  }

  // ---- Users and member management ----
  if (community !== undefined && user !== undefined) {
    const [communityId, userId] = [community, user];
    await r.ok("getUser", () => client.getUser({ userId, communityId }));
    await r.ok("muteMember", () =>
      client.muteMember({ communityId, userId, durationSecs: 60, channelId: channel }),
    );
    await r.ok("unmuteMember", () => client.unmuteMember({ communityId, userId }));
    // A service error when the test member is not banned still counts as reachable.
    await r.reachable("unbanMember", () => client.unbanMember({ communityId, userId }));
    if (role !== undefined) {
      await r.ok("updateMemberRoles(add)", () =>
        client.updateMemberRoles({ communityId, memberId: userId, add: [role] }),
      );
      await r.ok("updateMemberRoles(remove)", () =>
        client.updateMemberRoles({ communityId, memberId: userId, remove: [role] }),
      );
    } else {
      r.skip("updateMemberRoles", "TGG_ROLE_ID is unset");
    }
    await r.ok("setUserCard", () =>
      client.setUserCard({
        userId,
        communityId,
        card: { upper: "SDK smoke test", lower: "deleted shortly" },
      }),
    );
    await r.ok("deleteUserCard", () => client.deleteUserCard({ userId, communityId }));
  } else {
    for (const step of [
      "getUser",
      "muteMember",
      "unmuteMember",
      "unbanMember",
      "updateMemberRoles",
      "setUserCard",
      "deleteUserCard",
    ]) {
      r.skip(step, "TGG_COMMUNITY_ID or TGG_USER_ID is unset");
    }
  }

  // ---- Link channel (leaves a trace) ----
  if (community !== undefined && envFlag("TGG_SMOKE_CREATE_CHANNEL")) {
    const communityId = community;
    const created = await r.ok("createLinkChannel", () =>
      client.createLinkChannel({ communityId, name: "sdk-smoke", link: "https://example.com" }),
    );
    if (created !== undefined) {
      await r.ok("updateLinkChannel", () =>
        client.updateLinkChannel({
          communityId,
          channelId: created.channelId,
          link: "https://example.com/updated",
        }),
      );
      console.log(`     delete the link channel sdk-smoke (${created.channelId}) by hand`);
    }
  } else {
    r.skip("createLinkChannel", "TGG_SMOKE_CREATE_CHANNEL is not 1");
    r.skip("updateLinkChannel", "TGG_SMOKE_CREATE_CHANNEL is not 1");
  }

  // ---- Circle (publishing leaves a trace) ----
  if (circle === undefined) {
    for (const step of ["listTopics", "uploadImage", "createPost"]) {
      r.skip(step, "TGG_CIRCLE_ID is unset");
    }
  } else {
    const circleId = circle;
    await r.ok("listTopics", () => client.listTopics({ circleId }));
    if (envFlag("TGG_SMOKE_CIRCLE")) {
      const bytes = await sharp({
        create: { width: 64, height: 48, channels: 3, background: { r: 64, g: 128, b: 192 } },
      })
        .png()
        .toBuffer();
      const uploaded = await r.ok("uploadImage", () => client.uploadImage({ image: bytes }));
      if (uploaded !== undefined) {
        const post = await r.ok("createPost", async () => {
          const image = await attachmentFromImageBytes(uploaded.bestUrl, bytes);
          return client.createPost({
            circleId,
            title: "sdk-smoke",
            content: "SDK smoke test: post",
            cover: image,
            attachments: [image],
          });
        });
        if (post !== undefined) {
          console.log(
            `     there is no API to delete a post; delete the post sdk-smoke (${post.postId}) by hand`,
          );
        }
      } else {
        r.skip("createPost", "uploadImage failed");
      }
    } else {
      r.skip("uploadImage", "TGG_SMOKE_CIRCLE is not 1");
      r.skip("createPost", "TGG_SMOKE_CIRCLE is not 1");
    }
  }

  // ---- Slash commands ----
  if (envFlag("TGG_SMOKE_COMMANDS")) {
    await r.ok("installCommands", () =>
      client.installCommands({
        botId: me.botId,
        commands: [
          {
            name: "sdk_smoke",
            commandType: CommandType.ApplicationCommand,
            description: "SDK smoke test",
          },
        ],
      }),
    );
  } else {
    r.skip(
      "installCommands",
      "TGG_SMOKE_COMMANDS is not 1 (full replace; it wipes existing commands)",
    );
  }
  // A missing command ID that returns "command not found" still counts as reachable and changes
  // nothing.
  if (envId("TGG_COMMAND_ID") !== undefined) {
    r.skip(
      "updateCommand / deleteCommand",
      "a real TGG_COMMAND_ID is set; skipped so it is not deleted by mistake",
    );
  } else {
    await r.reachable("updateCommand", () =>
      client.updateCommand({
        botId: me.botId,
        commandId: 1,
        command: {
          name: "sdk_smoke",
          commandType: CommandType.ApplicationCommand,
          description: "x",
        },
      }),
    );
    await r.reachable("deleteCommand", () =>
      client.deleteCommand({ botId: me.botId, commandId: 1 }),
    );
  }

  // ---- Push result ----
  if (pushTask !== undefined) {
    console.log(`\nwaiting for push collection to finish (up to ${pushWait} seconds)...`);
    try {
      const events = await pushTask;
      r.passed++;
      const messages = events.filter((e) => e.type === "message").length;
      console.log(
        `PASS push.stream: the connection stayed up and received ${events.length} events (${messages} messages)`,
      );
      if (events.length === 0) {
        console.log(
          "     no events arrived. If you posted in the channel, check that push is enabled and the bot is in that channel",
        );
      }
    } catch (err) {
      r.failed++;
      console.log(`FAIL push.stream: ${(err as Error).message}`);
    } finally {
      await stream.close();
    }
  }

  console.log(`\nsummary: PASS ${r.passed}  FAIL ${r.failed}  SKIP ${r.skipped}`);
  return r.failed > 0 ? 1 : 0;
}

process.exitCode = await main();
