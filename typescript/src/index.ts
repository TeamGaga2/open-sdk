/**
 * Bot SDK for the TeamGaGa open platform.
 *
 * Maps each Bot API to an async method, and provides a push connection that receives messages
 * and events. All you need is a Bot Token:
 *
 * ```ts
 * import { Client } from "@teamgaga/open-sdk";
 *
 * const client = new Client({ token: "your-bot-token" });
 * await client.sendMessage({ channelId: "123", content: "hello from open-sdk" });
 * ```
 *
 * - Configuration: {@link Config}
 * - API overview: methods on {@link Client}
 * - Error handling: {@link SdkError} and its subclasses
 * - Receiving messages: {@link PushStream}
 *
 * The SDK covers only Bot APIs authenticated with a Bot Token. It does not include the
 * developer console, OAuth, or internal APIs. The SDK does not retry any request. See
 * {@link SdkError.retryable}.
 *
 * @module
 */

export {
  type BatchSendMessageArgs,
  Client,
  type ClientOptions,
  type CreatePostArgs,
  type FetchLike,
  MAX_BATCH_CHANNELS,
  MAX_COMMANDS,
  MAX_CONTENT_CHARS,
  MAX_MARKDOWN_CHARS,
  MAX_MESSAGE_SLOTS,
  MAX_ROLE_MEMBERS_PAGE,
  type SendMarkdownMessageArgs,
  type SendMessageArgs,
  USER_AGENT,
} from "./client.js";
export {
  Config,
  ConfigError,
  type ConfigOptions,
  DEFAULT_BASE_URL,
  DEFAULT_CONNECT_TIMEOUT_MS,
  DEFAULT_TIMEOUT_MS,
  ENV_BASE_URL,
  ENV_TOKEN,
  type Logger,
  Token,
} from "./config.js";
export {
  AppDisabledError,
  BuildError,
  DecodeError,
  HttpStatusError,
  ImageError,
  ImageErrorKind,
  NetworkError,
  RateLimitedError,
  RequestTimeoutError,
  SdkError,
  ServiceError,
  ServiceErrorKind,
  UnauthorizedError,
} from "./errors.js";
export type {
  BotId,
  Branded,
  ChannelId,
  CommandId,
  CommunityId,
  IdLike,
  MessageId,
  PostId,
  RoleId,
  TopicId,
  UserId,
} from "./ids.js";
export { attachmentFromImageBytes, MAX_IMAGE_BYTES } from "./imaging.js";
export {
  type Attachment,
  type BatchSendResult,
  type Bot,
  type Channel,
  type ChannelMessage,
  ChannelType,
  type Command,
  type CommandChoice,
  type CommandOption,
  CommandOptionType,
  CommandType,
  type Community,
  type CreatedChannel,
  type CreatedPost,
  DisplayMode,
  InviteCodeState,
  type InviteCodeStatus,
  MessageType,
  type Role,
  type SentMessage,
  type Topic,
  type UploadedImage,
  type User,
  type UserCard,
  type UserCardImage,
  type UserCardLine,
  VisibleLevel,
  validateCommand,
} from "./models.js";
export {
  type Author,
  type CallbackEvent,
  DEFAULT_IDLE_TIMEOUT_MS,
  type EventPayload,
  type InteractionCreateEvent,
  MAX_BATCH_LIMIT,
  MAX_RECONNECT_DELAY_MS,
  type MemberJoinEvent,
  type MemberLeaveEvent,
  type MessageDeleteEvent,
  PushError,
  PushErrorKind,
  type PushEvent,
  PushFilter,
  type PushMessage,
  type PushOptions,
  PushStream,
  type ReactionEvent,
  type ReconnectedEvent,
  type ReconnectingEvent,
  type UnknownEvent,
} from "./push.js";
export { VERSION } from "./version.js";
