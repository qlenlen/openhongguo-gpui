package main

import (
	"bufio"
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"os"
	"path/filepath"
	"sync"
	"time"

	"github.com/beilunyang/openhongguo/adapters"
	"github.com/beilunyang/openhongguo/sdk"
	"github.com/beilunyang/openhongguo/sdk/model"
)

type rpcRequest struct {
	ID     uint64          `json:"id"`
	Method string          `json:"method"`
	Params json.RawMessage `json:"params,omitempty"`
}

type rpcError struct {
	Code         string `json:"code"`
	Message      string `json:"message"`
	Retryable    bool   `json:"retryable,omitempty"`
	RetryAfterMs int64  `json:"retry_after_ms,omitempty"`
}

type rpcResponse struct {
	ID     uint64    `json:"id"`
	Result any       `json:"result,omitempty"`
	Error  *rpcError `json:"error,omitempty"`
}

type playbackResponse struct {
	Playback   *model.Playback   `json:"playback"`
	ContentKey *model.ContentKey `json:"content_key,omitempty"`
}

func defaultProfilePath() string {
	dir, err := os.UserConfigDir()
	if err != nil || dir == "" {
		dir = os.TempDir()
	}
	target := filepath.Join(dir, "openhongguo-gpui")
	_ = os.MkdirAll(target, 0o755)
	return filepath.Join(target, "anonymous.json")
}

func errorCode(err error) string {
	switch {
	case errors.Is(err, sdk.ErrInvalidOptions):
		return "INVALID_OPTIONS"
	case errors.Is(err, sdk.ErrProfileNotFound):
		return "PROFILE_NOT_FOUND"
	case errors.Is(err, sdk.ErrSignerUnavailable):
		return "SIGNER_UNAVAILABLE"
	case errors.Is(err, sdk.ErrAuthenticationRequired):
		return "AUTHENTICATION_REQUIRED"
	case errors.Is(err, sdk.ErrNotProtected):
		return "NOT_PROTECTED"
	case errors.Is(err, sdk.ErrDRMProtected):
		return "DRM_PROTECTED"
	case errors.Is(err, sdk.ErrAnonymousLimited):
		return "ANONYMOUS_LIMITED"
	case errors.Is(err, sdk.ErrRateLimited):
		return "RATE_LIMITED"
	case errors.Is(err, sdk.ErrTransport):
		return "TRANSPORT"
	case errors.Is(err, sdk.ErrSignatureRejected):
		return "SIGNATURE_REJECTED"
	case errors.Is(err, sdk.ErrContentUnavailable):
		return "CONTENT_UNAVAILABLE"
	case errors.Is(err, sdk.ErrParamInvalid):
		return "PARAM_INVALID"
	case errors.Is(err, sdk.ErrChallengeRequired):
		return "CHALLENGE_REQUIRED"
	case errors.Is(err, sdk.ErrDeviceRejected):
		return "DEVICE_REJECTED"
	case errors.Is(err, sdk.ErrEndOfList):
		return "END_OF_LIST"
	case errors.Is(err, sdk.ErrAlbumUnavailable):
		return "ALBUM_UNAVAILABLE"
	default:
		return "INTERNAL_ERROR"
	}
}

func toRPCError(err error) *rpcError {
	re := &rpcError{
		Code:      errorCode(err),
		Message:   err.Error(),
		Retryable: sdk.Retryable(err),
	}
	if d := sdk.RetryAfter(err, 0); d > 0 {
		re.RetryAfterMs = d.Milliseconds()
	}
	return re
}

func dispatch(ctx context.Context, client *sdk.Client, method string, raw json.RawMessage) (any, error) {
	switch method {
	case "ping":
		return map[string]any{"status": "ok", "version": "0.1.0"}, nil

	case "discover":
		var p struct {
			Channel string `json:"channel"`
			Cursor  string `json:"cursor"`
		}
		if len(raw) > 0 {
			if err := json.Unmarshal(raw, &p); err != nil {
				return nil, fmt.Errorf("invalid discover params: %w", err)
			}
		}
		return client.Discover(ctx, sdk.DiscoverOptions{
			Channel: p.Channel,
			Cursor:  p.Cursor,
		})

	case "search":
		var p struct {
			Query    string   `json:"query"`
			Tab      string   `json:"tab"`
			Cursor   string   `json:"cursor"`
			PageSize int      `json:"page_size"`
			Filters  []string `json:"filters"`
		}
		if err := json.Unmarshal(raw, &p); err != nil {
			return nil, fmt.Errorf("invalid search params: %w", err)
		}
		return client.Search(ctx, p.Query, sdk.SearchOptions{
			Tab:      p.Tab,
			Cursor:   p.Cursor,
			PageSize: p.PageSize,
			Filters:  p.Filters,
		})

	case "hot_search":
		return client.HotSearch(ctx)

	case "suggest":
		var p struct {
			Prefix string `json:"prefix"`
		}
		if err := json.Unmarshal(raw, &p); err != nil {
			return nil, fmt.Errorf("invalid suggest params: %w", err)
		}
		return client.Suggest(ctx, p.Prefix)

	case "new_releases":
		var p struct {
			Date   string `json:"date"`
			Cursor string `json:"cursor"`
		}
		if len(raw) > 0 {
			if err := json.Unmarshal(raw, &p); err != nil {
				return nil, fmt.Errorf("invalid new_releases params: %w", err)
			}
		}
		return client.NewReleases(ctx, sdk.NewReleaseQuery{
			Date:   p.Date,
			Cursor: p.Cursor,
		})

	case "short_rank":
		var p struct {
			Content string `json:"content"`
			Board   string `json:"board"`
			Cursor  string `json:"cursor"`
		}
		if len(raw) > 0 {
			if err := json.Unmarshal(raw, &p); err != nil {
				return nil, fmt.Errorf("invalid short_rank params: %w", err)
			}
		}
		return client.ShortRank(ctx, sdk.ShortRankQuery{
			Content: p.Content,
			Board:   p.Board,
			Cursor:  p.Cursor,
		})

	case "get_series":
		var p struct {
			SeriesID string `json:"series_id"`
		}
		if err := json.Unmarshal(raw, &p); err != nil {
			return nil, fmt.Errorf("invalid get_series params: %w", err)
		}
		return client.GetSeries(ctx, p.SeriesID)

	case "list_episodes":
		var p struct {
			SeriesID string `json:"series_id"`
			Cursor   string `json:"cursor"`
			PageSize int    `json:"page_size"`
		}
		if err := json.Unmarshal(raw, &p); err != nil {
			return nil, fmt.Errorf("invalid list_episodes params: %w", err)
		}
		return client.ListEpisodes(ctx, p.SeriesID, sdk.EpisodeOptions{
			Cursor:   p.Cursor,
			PageSize: p.PageSize,
		})

	case "list_danmaku":
		var p struct {
			SeriesID  string `json:"series_id"`
			EpisodeID string `json:"episode_id"`
			Cursor    string `json:"cursor"`
			StartMs   int64  `json:"start_ms"`
			PageSize  int    `json:"page_size"`
		}
		if err := json.Unmarshal(raw, &p); err != nil {
			return nil, fmt.Errorf("invalid list_danmaku params: %w", err)
		}
		return client.ListDanmaku(ctx, p.SeriesID, p.EpisodeID, sdk.DanmakuOptions{
			Cursor:   p.Cursor,
			StartMs:  p.StartMs,
			PageSize: p.PageSize,
		})

	case "series_recommend":
		var p struct {
			SeriesID string `json:"series_id"`
		}
		if err := json.Unmarshal(raw, &p); err != nil {
			return nil, fmt.Errorf("invalid series_recommend params: %w", err)
		}
		return client.SeriesRecommend(ctx, p.SeriesID)

	case "resolve_playback":
		var p struct {
			EpisodeID string `json:"episode_id"`
		}
		if err := json.Unmarshal(raw, &p); err != nil {
			return nil, fmt.Errorf("invalid resolve_playback params: %w", err)
		}
		pb, err := client.ResolvePlayback(ctx, p.EpisodeID, sdk.PlaybackOptions{})
		if err != nil {
			if errors.Is(err, sdk.ErrDRMProtected) && pb != nil {
				key, keyErr := sdk.ContentKey(pb)
				if keyErr != nil {
					return nil, keyErr
				}
				return &playbackResponse{
					Playback:   pb,
					ContentKey: &key,
				}, nil
			}
			return nil, err
		}
		return &playbackResponse{Playback: pb}, nil

	case "reset_device":
		if err := client.ResetDevice(ctx); err != nil {
			return nil, err
		}
		return map[string]bool{"ok": true}, nil

	default:
		return nil, fmt.Errorf("unknown method: %s", method)
	}
}

func main() {
	profilePath := flag.String("profile", defaultProfilePath(), "path to anonymous device profile json")
	signerURL := flag.String("signer-url", os.Getenv("OHG_SIGNER_URL"), "optional remote signer URL")
	signerToken := flag.String("signer-token", os.Getenv("OHG_SIGNER_TOKEN"), "optional remote signer token")
	flag.Parse()

	opts := sdk.Options{
		RetryAttempts: 3,
		SignerURL:     *signerURL,
		SignerToken:   *signerToken,
	}
	client, err := adapters.NewClient(*profilePath, opts)
	if err != nil {
		fmt.Fprintf(os.Stderr, "failed to initialize openhongguo client: %v\n", err)
		os.Exit(1)
	}

	var writeMu sync.Mutex
	enc := json.NewEncoder(os.Stdout)
	send := func(resp rpcResponse) {
		writeMu.Lock()
		defer writeMu.Unlock()
		_ = enc.Encode(resp)
	}

	scanner := bufio.NewScanner(os.Stdin)
	scanner.Buffer(make([]byte, 0, 64*1024), 8*1024*1024)

	var wg sync.WaitGroup
	for scanner.Scan() {
		line := scanner.Bytes()
		if len(line) == 0 {
			continue
		}
		var req rpcRequest
		if err := json.Unmarshal(line, &req); err != nil {
			send(rpcResponse{
				ID:    0,
				Error: &rpcError{Code: "INVALID_JSON", Message: err.Error()},
			})
			continue
		}
		wg.Add(1)
		go func(r rpcRequest) {
			defer wg.Done()
			ctx, cancel := context.WithTimeout(context.Background(), 35*time.Second)
			defer cancel()
			res, err := dispatch(ctx, client, r.Method, r.Params)
			if err != nil {
				send(rpcResponse{ID: r.ID, Error: toRPCError(err)})
				return
			}
			send(rpcResponse{ID: r.ID, Result: res})
		}(req)
	}
	wg.Wait()
}
