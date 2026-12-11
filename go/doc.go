// Package teamgaga is the Bot SDK for the TeamGaGa open platform.
//
// The package maps each Bot API to an async-style method that takes a
// [context.Context] and reports failures as an [SDKError]. A push connection
// receives messages and events.
//
// Create one client for the whole process and reuse it:
//
//	client, err := teamgaga.NewClient("your-bot-token")
//	if err != nil {
//		log.Fatal(err)
//	}
//	me, err := client.GetMe(ctx)
//	if err != nil {
//		log.Fatal(err)
//	}
//	fmt.Println("logged in as", me.Name)
//
// # Design
//
// Constructors return interfaces, so callers can substitute a mock and the
// implementation stays free to change. Every operation that can block takes a
// [context.Context] as its first argument. Dependencies such as the HTTP client
// and logger are injected through [Config]; the SDK reads no global state and
// performs no implicit initialization.
//
// # Errors
//
// Every API failure is an [SDKError]. Use [errors.AsType] to inspect a concrete
// type:
//
//	if serviceErr, ok := errors.AsType[*teamgaga.ServiceError](err); ok {
//		fmt.Println(serviceErr.Kind, serviceErr.Code)
//	}
//
// The SDK never retries an HTTP request. [SDKError.Retryable] reports whether a
// retry might succeed; the caller decides.
//
// # Receiving messages
//
// Use [Pusher.Push] to open a push connection and [PushStream.Next] to read
// items in order:
//
//	stream, err := client.Push(ctx, teamgaga.PushOptions{Filter: teamgaga.PushFilterMessages})
//	if err != nil {
//		log.Fatal(err)
//	}
//	defer stream.Close()
//	for {
//		event, err := stream.Next(ctx)
//		if errors.Is(err, io.EOF) {
//			break
//		}
//		if err != nil {
//			log.Fatal(err)
//		}
//		if message, ok := event.(teamgaga.MessageEvent); ok {
//			if message.Content != nil {
//				fmt.Println(*message.Content)
//			}
//		}
//	}
package teamgaga
