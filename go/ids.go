package teamgaga

import (
	"encoding/json"
	"fmt"
	"strconv"
	"strings"
)

// Platform IDs are unsigned 64-bit snowflakes. Each kind has a distinct Go
// type, so a channel ID cannot be passed where a message ID belongs. Convert
// with a plain type conversion: teamgaga.ChannelID(123).
//
// Every ID marshals to a decimal JSON string, so it can be passed back to the
// API, and unmarshals from either a string or a number.

// BotID is a bot ID. It is the same as the application ID.
type BotID uint64

// CommunityID is a community ID.
type CommunityID uint64

// ChannelID is a channel ID. A category is also a channel, so it uses this
// type too.
type ChannelID uint64

// MessageID is a message ID.
type MessageID uint64

// UserID is a user ID.
type UserID uint64

// RoleID is a role ID.
type RoleID uint64

// CommandID is a slash-command ID.
type CommandID uint64

// PostID is a post ID.
type PostID uint64

// TopicID is a topic ID.
type TopicID uint64

// Uint64 returns the raw value.
func (id BotID) Uint64() uint64 { return uint64(id) }

// Uint64 returns the raw value.
func (id CommunityID) Uint64() uint64 { return uint64(id) }

// Uint64 returns the raw value.
func (id ChannelID) Uint64() uint64 { return uint64(id) }

// Uint64 returns the raw value.
func (id MessageID) Uint64() uint64 { return uint64(id) }

// Uint64 returns the raw value.
func (id UserID) Uint64() uint64 { return uint64(id) }

// Uint64 returns the raw value.
func (id RoleID) Uint64() uint64 { return uint64(id) }

// Uint64 returns the raw value.
func (id CommandID) Uint64() uint64 { return uint64(id) }

// Uint64 returns the raw value.
func (id PostID) Uint64() uint64 { return uint64(id) }

// Uint64 returns the raw value.
func (id TopicID) Uint64() uint64 { return uint64(id) }

// IsZero reports whether the ID is zero.
func (id BotID) IsZero() bool { return id == 0 }

// IsZero reports whether the ID is zero.
func (id CommunityID) IsZero() bool { return id == 0 }

// IsZero reports whether the ID is zero.
func (id ChannelID) IsZero() bool { return id == 0 }

// IsZero reports whether the ID is zero.
func (id MessageID) IsZero() bool { return id == 0 }

// IsZero reports whether the ID is zero.
func (id UserID) IsZero() bool { return id == 0 }

// IsZero reports whether the ID is zero.
func (id RoleID) IsZero() bool { return id == 0 }

// IsZero reports whether the ID is zero.
func (id CommandID) IsZero() bool { return id == 0 }

// IsZero reports whether the ID is zero.
func (id PostID) IsZero() bool { return id == 0 }

// IsZero reports whether the ID is zero.
func (id TopicID) IsZero() bool { return id == 0 }

// String returns the decimal representation.
func (id BotID) String() string { return strconv.FormatUint(uint64(id), 10) }

// String returns the decimal representation.
func (id CommunityID) String() string { return strconv.FormatUint(uint64(id), 10) }

// String returns the decimal representation.
func (id ChannelID) String() string { return strconv.FormatUint(uint64(id), 10) }

// String returns the decimal representation.
func (id MessageID) String() string { return strconv.FormatUint(uint64(id), 10) }

// String returns the decimal representation.
func (id UserID) String() string { return strconv.FormatUint(uint64(id), 10) }

// String returns the decimal representation.
func (id RoleID) String() string { return strconv.FormatUint(uint64(id), 10) }

// String returns the decimal representation.
func (id CommandID) String() string { return strconv.FormatUint(uint64(id), 10) }

// String returns the decimal representation.
func (id PostID) String() string { return strconv.FormatUint(uint64(id), 10) }

// String returns the decimal representation.
func (id TopicID) String() string { return strconv.FormatUint(uint64(id), 10) }

// MarshalJSON encodes the ID as a decimal string.
func (id BotID) MarshalJSON() ([]byte, error) { return marshalID(uint64(id)), nil }

// MarshalJSON encodes the ID as a decimal string.
func (id CommunityID) MarshalJSON() ([]byte, error) { return marshalID(uint64(id)), nil }

// MarshalJSON encodes the ID as a decimal string.
func (id ChannelID) MarshalJSON() ([]byte, error) { return marshalID(uint64(id)), nil }

// MarshalJSON encodes the ID as a decimal string.
func (id MessageID) MarshalJSON() ([]byte, error) { return marshalID(uint64(id)), nil }

// MarshalJSON encodes the ID as a decimal string.
func (id UserID) MarshalJSON() ([]byte, error) { return marshalID(uint64(id)), nil }

// MarshalJSON encodes the ID as a decimal string.
func (id RoleID) MarshalJSON() ([]byte, error) { return marshalID(uint64(id)), nil }

// MarshalJSON encodes the ID as a decimal string.
func (id CommandID) MarshalJSON() ([]byte, error) { return marshalID(uint64(id)), nil }

// MarshalJSON encodes the ID as a decimal string.
func (id PostID) MarshalJSON() ([]byte, error) { return marshalID(uint64(id)), nil }

// MarshalJSON encodes the ID as a decimal string.
func (id TopicID) MarshalJSON() ([]byte, error) { return marshalID(uint64(id)), nil }

// UnmarshalJSON accepts a decimal string or a JSON number.
func (id *BotID) UnmarshalJSON(data []byte) error {
	v, err := parseIDJSON(data)
	if err != nil {
		return err
	}
	*id = BotID(v)
	return nil
}

// UnmarshalJSON accepts a decimal string or a JSON number.
func (id *CommunityID) UnmarshalJSON(data []byte) error {
	v, err := parseIDJSON(data)
	if err != nil {
		return err
	}
	*id = CommunityID(v)
	return nil
}

// UnmarshalJSON accepts a decimal string or a JSON number.
func (id *ChannelID) UnmarshalJSON(data []byte) error {
	v, err := parseIDJSON(data)
	if err != nil {
		return err
	}
	*id = ChannelID(v)
	return nil
}

// UnmarshalJSON accepts a decimal string or a JSON number.
func (id *MessageID) UnmarshalJSON(data []byte) error {
	v, err := parseIDJSON(data)
	if err != nil {
		return err
	}
	*id = MessageID(v)
	return nil
}

// UnmarshalJSON accepts a decimal string or a JSON number.
func (id *UserID) UnmarshalJSON(data []byte) error {
	v, err := parseIDJSON(data)
	if err != nil {
		return err
	}
	*id = UserID(v)
	return nil
}

// UnmarshalJSON accepts a decimal string or a JSON number.
func (id *RoleID) UnmarshalJSON(data []byte) error {
	v, err := parseIDJSON(data)
	if err != nil {
		return err
	}
	*id = RoleID(v)
	return nil
}

// UnmarshalJSON accepts a decimal string or a JSON number.
func (id *CommandID) UnmarshalJSON(data []byte) error {
	v, err := parseIDJSON(data)
	if err != nil {
		return err
	}
	*id = CommandID(v)
	return nil
}

// UnmarshalJSON accepts a decimal string or a JSON number.
func (id *PostID) UnmarshalJSON(data []byte) error {
	v, err := parseIDJSON(data)
	if err != nil {
		return err
	}
	*id = PostID(v)
	return nil
}

// UnmarshalJSON accepts a decimal string or a JSON number.
func (id *TopicID) UnmarshalJSON(data []byte) error {
	v, err := parseIDJSON(data)
	if err != nil {
		return err
	}
	*id = TopicID(v)
	return nil
}

func marshalID(v uint64) []byte {
	return []byte(`"` + strconv.FormatUint(v, 10) + `"`)
}

func parseIDJSON(data []byte) (uint64, error) {
	text := strings.TrimSpace(string(data))
	if text == "" || text == "null" {
		return 0, fmt.Errorf("id is empty")
	}
	if text[0] == '"' {
		var value string
		if err := json.Unmarshal(data, &value); err != nil {
			return 0, err
		}
		text = strings.TrimSpace(value)
		if text == "" {
			return 0, fmt.Errorf("id is empty")
		}
	}
	v, err := strconv.ParseUint(text, 10, 64)
	if err != nil {
		return 0, fmt.Errorf("invalid id %q: %w", text, err)
	}
	return v, nil
}
