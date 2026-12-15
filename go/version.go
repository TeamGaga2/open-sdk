package teamgaga

// Version is the SDK version.
const Version = "0.2.0"

// UserAgent is sent on every HTTP request and WebSocket handshake. The gateway
// WAF rejects requests that have no User-Agent.
const UserAgent = "teamgaga-bot-go/" + Version
