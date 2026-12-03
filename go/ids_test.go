package teamgaga

import (
	"encoding/json"
	"math"
	"testing"
)

func TestIDJSONRoundTrip(t *testing.T) {
	value := UserID(math.MaxUint64)
	encoded, err := json.Marshal(value)
	if err != nil {
		t.Fatalf("marshal: %v", err)
	}
	if string(encoded) != `"18446744073709551615"` {
		t.Errorf("marshal = %s", encoded)
	}

	tests := []struct {
		input string
		want  UserID
	}{
		{`"18446744073709551615"`, UserID(math.MaxUint64)},
		{`42`, UserID(42)},
		{`"42"`, UserID(42)},
	}
	for _, test := range tests {
		var decoded UserID
		if err := json.Unmarshal([]byte(test.input), &decoded); err != nil {
			t.Fatalf("unmarshal %s: %v", test.input, err)
		}
		if decoded != test.want {
			t.Errorf("unmarshal %s = %d, want %d", test.input, decoded, test.want)
		}
	}
}

func TestIDRejectsInvalidJSON(t *testing.T) {
	for _, input := range []string{`null`, `""`, `"abc"`, `-1`, `1.5`, `"18446744073709551616"`} {
		var id UserID
		if err := json.Unmarshal([]byte(input), &id); err == nil {
			t.Errorf("unmarshal %s unexpectedly succeeded", input)
		}
	}
}

func TestIDStringAndZero(t *testing.T) {
	var id ChannelID
	if !id.IsZero() || id.String() != "0" || id.Uint64() != 0 {
		t.Errorf("zero channel id = %v/%s/%d", id.IsZero(), id.String(), id.Uint64())
	}
	id = ChannelID(9007199254740993)
	if id.IsZero() || id.String() != "9007199254740993" {
		t.Errorf("channel id = %v/%s", id.IsZero(), id.String())
	}
}
