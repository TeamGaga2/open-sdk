package teamgaga

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"reflect"
	"strconv"
	"strings"
	"testing"
)

const testCircle = ChannelID(5)

func testCover() Attachment {
	blurHash := "L00000fQfQfQ"
	contentType := "image/png"
	width := uint32(6)
	height := uint32(4)
	return Attachment{
		Filename:    "c.png",
		URL:         "https://cdn/c.png",
		Size:        3,
		ContentType: &contentType,
		Width:       &width,
		Height:      &height,
		BlurHash:    &blurHash,
	}
}

func TestListTopics(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodGet || r.URL.Path != "/api/bot/v1/circle/topic/5" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		query := r.URL.Query()
		if query.Has("page") || query.Has("size") || query.Has("topic_id") {
			t.Errorf("query = %v", query)
		}
		writeSuccess(t, w, []any{map[string]any{
			"topic_id":         "11",
			"name":             "news",
			"post_number":      3,
			"post_pv_number":   40,
			"post_like_number": 5,
			"position":         1,
		}})
	})
	topics, err := client.ListTopics(context.Background(), ListTopicsParams{CircleID: testCircle})
	if err != nil {
		t.Fatalf("ListTopics: %v", err)
	}
	if len(topics) != 1 {
		t.Fatalf("topics = %+v", topics)
	}
	want := Topic{TopicID: 11, Name: "news", PostNumber: 3, PostPVNumber: 40, PostLikeNumber: 5, Position: 1}
	if topics[0] != want {
		t.Errorf("topic = %+v, want %+v", topics[0], want)
	}
}

func TestListTopicsPagingAndEmptyData(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/api/bot/v1/circle/topic/5" {
			t.Errorf("path = %s", r.URL.Path)
		}
		query := r.URL.Query()
		if query.Get("page") != "2" || query.Get("size") != "20" || query.Get("topic_id") != "11" {
			t.Errorf("query = %v", query)
		}
		writeSuccess(t, w, nil)
	})
	page := uint32(2)
	limit := uint32(20)
	topicID := TopicID(11)
	topics, err := client.ListTopics(context.Background(), ListTopicsParams{
		CircleID: testCircle,
		Page:     &page,
		Limit:    &limit,
		TopicID:  &topicID,
	})
	if err != nil {
		t.Fatalf("ListTopics: %v", err)
	}
	if len(topics) != 0 {
		t.Errorf("topics = %+v", topics)
	}
}

func TestListTopicsValidatesLocally(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		t.Error("the request should not be sent")
	})
	_, err := client.ListTopics(context.Background(), ListTopicsParams{})
	var buildErr *BuildError
	if !errors.As(err, &buildErr) || buildErr.Field != "circle_id" {
		t.Fatalf("missing circle error = %#v", err)
	}
	page := uint32(0)
	_, err = client.ListTopics(context.Background(), ListTopicsParams{CircleID: testCircle, Page: &page})
	if !errors.As(err, &buildErr) || buildErr.Field != "page" {
		t.Fatalf("page zero error = %#v", err)
	}
}

func TestListTopicsErrors(t *testing.T) {
	tests := []struct {
		code int
		kind ServiceErrorKind
	}{
		{1002, ServiceKindCircleNotFound},
		{1200, ServiceKindPermissionDenied},
	}
	for _, test := range tests {
		t.Run(strconv.Itoa(test.code), func(t *testing.T) {
			client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
				writeEnvelope(w, http.StatusOK, test.code, "nope")
			})
			_, err := client.ListTopics(context.Background(), ListTopicsParams{CircleID: testCircle})
			var serviceErr *ServiceError
			if !errors.As(err, &serviceErr) || serviceErr.Kind != test.kind || serviceErr.Operation != "list_topics" {
				t.Fatalf("error = %#v", err)
			}
		})
	}
}

func TestCreatePostMinimal(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost || r.URL.Path != "/api/bot/v1/circle/post/5" {
			t.Errorf("request = %s %s", r.Method, r.URL.Path)
		}
		body := decodeBody(t, r)
		if body["title"] != "hello" || body["content"] != "world" {
			t.Errorf("body = %#v", body)
		}
		cover, ok := body["cover"].(string)
		if !ok {
			t.Fatalf("cover has type %T, want string", body["cover"])
		}
		if cover != `{"filename":"c.png","url":"https://cdn/c.png","size":3,"content_type":"image/png","width":6,"height":4,"blur_hash":"L00000fQfQfQ"}` {
			t.Errorf("cover = %s", cover)
		}
		if _, ok := body["topic_id"]; ok {
			t.Errorf("topic_id = %v", body["topic_id"])
		}
		writeSuccess(t, w, map[string]any{
			"post_id":      "77",
			"community_id": "9",
			"channel_id":   "5",
			"topic_id":     nil,
		})
	})
	post, err := client.CreatePost(context.Background(), CreatePostParams{
		CircleID: testCircle,
		Title:    "hello",
		Content:  "world",
		Cover:    testCover(),
	})
	if err != nil {
		t.Fatalf("CreatePost: %v", err)
	}
	if post.PostID != 77 || post.CommunityID != 9 || post.ChannelID != testCircle || post.TopicID != nil {
		t.Errorf("post = %+v", post)
	}
}

func TestCreatePostFull(t *testing.T) {
	second := NewAttachment("b.jpg", "https://cdn/b.jpg", 9)
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		body := decodeBody(t, r)
		if body["topic_id"] != "11" {
			t.Errorf("topic_id = %v", body["topic_id"])
		}
		mentions, ok := body["mentions"].([]any)
		if !ok || len(mentions) != 2 || mentions[0] != "7" || mentions[1] != "8" {
			t.Errorf("mentions = %#v", body["mentions"])
		}
		roles, ok := body["mention_roles"].([]any)
		if !ok || len(roles) != 1 || roles[0] != "3" {
			t.Errorf("mention_roles = %#v", body["mention_roles"])
		}
		if _, ok := body["post_type"]; ok {
			t.Errorf("post_type = %v", body["post_type"])
		}
		if _, ok := body["has_video"]; ok {
			t.Errorf("has_video = %v", body["has_video"])
		}
		coverText, ok := body["cover"].(string)
		if !ok {
			t.Fatalf("cover has type %T, want string", body["cover"])
		}
		var coverBack Attachment
		if err := json.Unmarshal([]byte(coverText), &coverBack); err != nil {
			t.Fatalf("parse cover: %v", err)
		}
		if !reflect.DeepEqual(coverBack, testCover()) {
			t.Errorf("cover back = %#v", coverBack)
		}
		attachmentsText, ok := body["attachments"].(string)
		if !ok {
			t.Fatalf("attachments has type %T, want string", body["attachments"])
		}
		var attachmentsBack []Attachment
		if err := json.Unmarshal([]byte(attachmentsText), &attachmentsBack); err != nil {
			t.Fatalf("parse attachments: %v", err)
		}
		if !reflect.DeepEqual(attachmentsBack, []Attachment{testCover(), second}) {
			t.Errorf("attachments back = %#v", attachmentsBack)
		}
		writeSuccess(t, w, map[string]any{
			"post_id":      "77",
			"community_id": "9",
			"channel_id":   "5",
			"topic_id":     "11",
		})
	})
	topicID := TopicID(11)
	post, err := client.CreatePost(context.Background(), CreatePostParams{
		CircleID:     testCircle,
		Title:        "hello",
		Content:      "world",
		Cover:        testCover(),
		TopicID:      &topicID,
		Mentions:     []UserID{7, 8},
		MentionRoles: []RoleID{3},
		Attachments:  []Attachment{testCover(), second},
	})
	if err != nil {
		t.Fatalf("CreatePost: %v", err)
	}
	if post.TopicID == nil || *post.TopicID != 11 {
		t.Errorf("post = %+v", post)
	}
}

func TestCreatePostValidatesLocally(t *testing.T) {
	client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
		t.Error("the request should not be sent")
	})
	var buildErr *BuildError
	_, err := client.CreatePost(context.Background(), CreatePostParams{
		CircleID: testCircle,
		Title:    "t",
		Content:  "c",
	})
	if !errors.As(err, &buildErr) || buildErr.Field != "cover" {
		t.Fatalf("missing cover error = %#v", err)
	}
	_, err = client.CreatePost(context.Background(), CreatePostParams{
		Title:   "t",
		Content: "c",
		Cover:   testCover(),
	})
	if !errors.As(err, &buildErr) || buildErr.Field != "circle_id" {
		t.Fatalf("missing circle error = %#v", err)
	}
	_, err = client.CreatePost(context.Background(), CreatePostParams{
		CircleID: testCircle,
		Title:    "   ",
		Content:  "c",
		Cover:    testCover(),
	})
	if !errors.As(err, &buildErr) || buildErr.Field != "title" || !strings.Contains(buildErr.Reason, "blank") {
		t.Fatalf("blank title error = %#v", err)
	}
}

func TestCreatePostErrors(t *testing.T) {
	tests := []struct {
		code int
		kind ServiceErrorKind
	}{
		{1002, ServiceKindCircleNotFound},
		{1011, ServiceKindContentRejected},
		{1200, ServiceKindPermissionDenied},
	}
	for _, test := range tests {
		t.Run(strconv.Itoa(test.code), func(t *testing.T) {
			client := testClient(t, func(w http.ResponseWriter, r *http.Request) {
				writeEnvelope(w, http.StatusOK, test.code, "nope")
			})
			_, err := client.CreatePost(context.Background(), CreatePostParams{
				CircleID: testCircle,
				Title:    "t",
				Content:  "c",
				Cover:    testCover(),
			})
			var serviceErr *ServiceError
			if !errors.As(err, &serviceErr) || serviceErr.Kind != test.kind || serviceErr.Operation != "create_post" {
				t.Fatalf("error = %#v", err)
			}
		})
	}
}

func TestPostAndTopicIDJSON(t *testing.T) {
	encoded, err := json.Marshal(TopicID(18446744073709551615))
	if err != nil {
		t.Fatalf("marshal: %v", err)
	}
	if string(encoded) != `"18446744073709551615"` {
		t.Errorf("topic id = %s", encoded)
	}
	var postID PostID
	if err := json.Unmarshal([]byte(`"77"`), &postID); err != nil || postID != 77 {
		t.Errorf("post id = %d, err = %v", postID, err)
	}
	if !(PostID(0)).IsZero() || PostID(77).String() != "77" || PostID(77).Uint64() != 77 {
		t.Error("PostID helpers are wrong")
	}
}
