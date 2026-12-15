package teamgaga

import (
	"bytes"
	"context"
	"encoding/json"
	"net/http"
	"net/url"
	"strings"
)

// ListTopicsParams holds the arguments for [Circles.ListTopics].
type ListTopicsParams struct {
	// CircleID is the circle. Required. A circle ID is the ID of a circle
	// channel.
	CircleID ChannelID
	// Page is the page number, starting at 1.
	Page *uint32
	// Limit is the number of entries per page. It is sent as the `size` query
	// parameter.
	Limit *uint32
	// TopicID returns only this topic.
	TopicID *TopicID
}

var listTopicsErrorKinds = map[int]ServiceErrorKind{
	1002: ServiceKindCircleNotFound,
	1200: ServiceKindPermissionDenied,
}

// ListTopics lists the topics of a circle. GET /bot/v1/circle/topic/{circle_id}
//
// The bot needs permission to view the circle.
func (c *client) ListTopics(ctx context.Context, params ListTopicsParams) ([]Topic, error) {
	if params.CircleID == 0 {
		return nil, &BuildError{Field: "circle_id", Reason: "is required"}
	}
	if params.Page != nil && *params.Page == 0 {
		return nil, &BuildError{Field: "page", Reason: "pages start at 1"}
	}
	query := url.Values{}
	if params.Page != nil {
		queryValue(query, "page", uint64(*params.Page))
	}
	if params.Limit != nil {
		queryValue(query, "size", uint64(*params.Limit))
	}
	if params.TopicID != nil {
		query.Set("topic_id", params.TopicID.String())
	}
	data, err := c.do(
		ctx,
		"list_topics",
		http.MethodGet,
		"/v1/circle/topic/"+params.CircleID.String(),
		query,
		nil,
		listTopicsErrorKinds,
	)
	if err != nil {
		return nil, err
	}
	return decodeList[Topic](data)
}

// CreatePostParams holds the arguments for [Circles.CreatePost].
type CreatePostParams struct {
	// CircleID is the circle. Required. A circle ID is the ID of a circle
	// channel.
	CircleID ChannelID
	// Title is the post title. Required, and must not be blank.
	Title string
	// Content is the post body. Required by the API; an empty string is sent
	// as-is and reviewed by the server.
	Content string
	// Cover is the cover image. Required. The cover is not added to Attachments;
	// to show the same image inside the post, also put it in Attachments.
	Cover Attachment
	// TopicID files the post under a topic. See [Circles.ListTopics].
	TopicID *TopicID
	// Mentions are users to mention.
	Mentions []UserID
	// MentionRoles are roles to mention.
	MentionRoles []RoleID
	// Attachments are extra attachments on the post.
	Attachments []Attachment
}

var createPostErrorKinds = map[int]ServiceErrorKind{
	1002: ServiceKindCircleNotFound,
	1011: ServiceKindContentRejected,
	1200: ServiceKindPermissionDenied,
}

// CreatePost publishes a post in a circle. POST /bot/v1/circle/post/{circle_id}
//
// A post needs a title, a body, and a cover image. The bot needs permission to
// post in the circle. The cover and attachments travel as JSON text inside the
// JSON body; callers pass [Attachment] values.
func (c *client) CreatePost(ctx context.Context, params CreatePostParams) (CreatedPost, error) {
	if params.CircleID == 0 {
		return CreatedPost{}, &BuildError{Field: "circle_id", Reason: "is required"}
	}
	if strings.TrimSpace(params.Title) == "" {
		return CreatedPost{}, &BuildError{Field: "title", Reason: "must not be blank"}
	}
	if params.Cover == (Attachment{}) {
		return CreatedPost{}, &BuildError{Field: "cover", Reason: "is required"}
	}

	cover, err := attachmentJSONText("cover", params.Cover)
	if err != nil {
		return CreatedPost{}, err
	}
	body := map[string]any{
		"title":   params.Title,
		"content": params.Content,
		"cover":   cover,
	}
	if params.TopicID != nil {
		body["topic_id"] = params.TopicID.String()
	}
	if len(params.Mentions) > 0 {
		body["mentions"] = idsToStrings(params.Mentions)
	}
	if len(params.MentionRoles) > 0 {
		body["mention_roles"] = idsToStrings(params.MentionRoles)
	}
	if len(params.Attachments) > 0 {
		attachments, err := attachmentsJSONText("attachments", params.Attachments)
		if err != nil {
			return CreatedPost{}, err
		}
		body["attachments"] = attachments
	}

	data, err := c.do(
		ctx,
		"create_post",
		http.MethodPost,
		"/v1/circle/post/"+params.CircleID.String(),
		nil,
		body,
		createPostErrorKinds,
	)
	if err != nil {
		return CreatedPost{}, err
	}
	post, err := decodeData[CreatedPost](data)
	if err != nil {
		return CreatedPost{}, err
	}
	return post, nil
}

func attachmentJSONText(field string, attachment Attachment) (string, error) {
	return encodeJSONText(field, attachment)
}

func attachmentsJSONText(field string, attachments []Attachment) (string, error) {
	return encodeJSONText(field, attachments)
}

func encodeJSONText(field string, value any) (string, error) {
	var buf bytes.Buffer
	encoder := json.NewEncoder(&buf)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(value); err != nil {
		return "", &BuildError{Field: field, Reason: err.Error()}
	}
	return strings.TrimSuffix(buf.String(), "\n"), nil
}
