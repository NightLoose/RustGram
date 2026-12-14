// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once
#include <cstdint>

// All spans are borrowed only during a call unless explicitly marked owned.
// Rust owns opaque handles from *_new through the matching *_free.
// Their C++ owners are noncopyable. Mutations require exclusive access.
struct TgcCall {
    uint8_t mode, reportedMode, reportedState;
    bool playing, kept, broadcastUp, rtcUp;
};
enum TgcAction : uint8_t { StartStream = 1, StopStream = 2, ReportState = 4, Online = 8, Handoff = 16 };
static_assert(sizeof(TgcCall) == 7);
extern "C" {
uint64_t tgc_countdown(int32_t, int64_t, int64_t);
uint64_t tgc_time_parts(int32_t);
bool tgc_curve(float,float,float,float,float*,uint32_t);
int64_t tgc_tag_target(const uint16_t *src, uint32_t length);
int32_t tgc_badge(const uint16_t *src, uint32_t length, int32_t color, int32_t icon, uint16_t *out, uint32_t capacity);
int32_t tgc_tile_sample(int32_t width, int32_t height, int32_t target);
uint64_t tgc_tile_rect(int32_t width, int32_t height, int32_t target);
uint64_t tgc_frame_stats(const int32_t *bins, uint32_t count, int64_t elapsed_ms);
TgcCall tgc_call_init();
uint8_t tgc_call_mode(TgcCall *, uint8_t mode, bool keep);
uint8_t tgc_call_tick(TgcCall *);
uint8_t tgc_call_rtc(TgcCall *, bool connected);
uint64_t tgc_screen(int32_t width, int32_t height);
int32_t tgc_orientation(int32_t angle, int32_t previous);
bool tgc_dialog_order(const int64_t *pairs, uint32_t rows, bool filter, int32_t *order);
uint64_t tgc_frame(int32_t current, int32_t count, int32_t end, bool directed, bool limited, int32_t repeat);
}

extern "C" {
uint64_t tgc_countdown(int32_t, int64_t, int64_t);
uint64_t tgc_time_parts(int32_t);
bool tgc_curve(float,float,float,float,float*,uint32_t);
// input has 2*count int64_t entries. output has room for 2*(count+1).
int32_t tgc_ranges_change(const int64_t *input, uint32_t count, int32_t op, int64_t a, int64_t b,
                          int64_t *output);
int64_t tgc_ranges_query(const int64_t *input, uint32_t count, int32_t op, int64_t offset, int64_t size);
}

#include <cstddef>
struct TgcStream;
struct TgcBudget;
struct TgcMessages;
extern "C" {
uint64_t tgc_countdown(int32_t, int64_t, int64_t);
uint64_t tgc_time_parts(int32_t);
bool tgc_curve(float,float,float,float,float*,uint32_t);
TgcBudget *tgc_budget_new(bool premium);
void tgc_budget_free(TgcBudget *);
bool tgc_budget_admit(TgcBudget *, uint32_t dc, bool small, uint32_t bytes, bool running);
TgcStream *tgc_stream_new();
void tgc_stream_free(TgcStream *);
// Transfers buffer ownership. Release is called exactly once, including empty chunks.
void tgc_stream_push(TgcStream *, void *buffer, const uint8_t *data, uint32_t len, void (*release)(void *));
bool tgc_stream_pending(const TgcStream *);
void tgc_stream_consume(TgcStream *, uint32_t bytes);
void tgc_stream_clear(TgcStream *);
uint32_t tgc_stream_peek(const TgcStream *, uint8_t *dst, uint32_t available);
TgcMessages *tgc_messages_new();
void tgc_messages_free(TgcMessages *);
void tgc_messages_reset(TgcMessages *);
uint32_t tgc_messages_sequence(TgcMessages *, bool increment);
int32_t tgc_messages_status(const TgcMessages *, int64_t);
void tgc_messages_seen(TgcMessages *, int64_t);
void tgc_messages_confirm(TgcMessages *, int64_t);
bool tgc_messages_changed(const TgcMessages *, int64_t);
void tgc_messages_record_change(TgcMessages *, int64_t);
size_t tgc_messages_count(const TgcMessages *);
bool tgc_messages_drain(TgcMessages *, int64_t *dst, size_t count);
}

struct TgcCursor {
    uint8_t *data = nullptr;
    uint32_t position = 0, limit = 0, capacity = 0;
    bool counting = false;
};
enum TgcPrimitive : uint8_t { WireByte = 1, WireBool = 2, WireInt = 4, WireBigInt = 5, WireLong = 8 };
extern "C" {
uint64_t tgc_countdown(int32_t, int64_t, int64_t);
uint64_t tgc_time_parts(int32_t);
bool tgc_curve(float,float,float,float,float*,uint32_t);
// data points to capacity bytes. For reads [position,limit) must be initialized.
// Source spans must cover offset+length bytes except in size-only mode.
bool tgc_put(TgcCursor *, const uint8_t *src, uint32_t offset, uint32_t length, bool tl);
uint8_t *tgc_take(TgcCursor *, uint32_t *length, bool tl);
void tgc_skip(TgcCursor *, uint32_t);
void tgc_compact(TgcCursor *);
bool tgc_put_number(TgcCursor *, uint8_t kind, uint64_t value);
bool tgc_get_number(TgcCursor *, uint8_t kind, uint64_t *value);
}

struct TgcMeter {
    float history[8] = {};
    float peak = 0, level = 0;
    uint32_t frames = 0, sinceVad = 0;
    bool voice = false;
};
static_assert(sizeof(TgcMeter) == 52);
extern "C" {
uint64_t tgc_countdown(int32_t, int64_t, int64_t);
uint64_t tgc_time_parts(int32_t);
bool tgc_curve(float,float,float,float,float*,uint32_t);
bool tgc_levels(TgcMeter *, const float *samples, uint32_t frames, void *detector, float (*analyze)(void *));
bool tgc_waveform(const uint8_t *, uint32_t bytes, float *output, uint32_t bars);
}

extern "C" {
uint64_t tgc_countdown(int32_t, int64_t, int64_t);
uint64_t tgc_time_parts(int32_t);
bool tgc_curve(float,float,float,float,float*,uint32_t);
uint64_t tgc_upload_plan(int64_t bytes, int64_t maxParts, bool big, bool slow);
int32_t tgc_upload_count(int64_t bytes, int32_t chunk, bool big, bool deferred);
int32_t tgc_upload_lane(const int32_t *load, uint32_t count, uint32_t sequence);
}

extern "C" bool tgc_grid(const float *ratios, int32_t items, int32_t columns, int32_t width, int32_t height,
                         bool stretch, int32_t *out);
// The epoll loop borrows the descriptor until close. submit consumes one
// complete record on success, including the unwritten tail, and returns only
// bytes sent on this call. Do not submit again until pending is false.
struct TgcTcp;
extern "C" {
uint64_t tgc_countdown(int32_t, int64_t, int64_t);
uint64_t tgc_time_parts(int32_t);
bool tgc_curve(float,float,float,float,float*,uint32_t);
TgcTcp *tgc_tcp_new();
void tgc_tcp_free(TgcTcp *);
void tgc_tcp_close(TgcTcp *);
int32_t tgc_tcp_open(TgcTcp *, const void *address, uint32_t size, bool largeBuffers);
int32_t tgc_tcp_error(const TgcTcp *);
int32_t tgc_tcp_read(const TgcTcp *, uint8_t *, uint32_t);
int32_t tgc_tcp_submit(TgcTcp *, const uint8_t *, uint32_t, bool report);
bool tgc_tcp_pending(const TgcTcp *);
int32_t tgc_tcp_flush(TgcTcp *);
bool tgc_network_wake(bool wasOnline, bool online, int32_t from, int32_t to);
bool tgc_expired(int64_t now, int64_t last, int64_t seconds);
}

struct TgcDecoder;
struct TgcPrefix { uint8_t bytes[4]; uint32_t width, padding; };
// data is valid for an Assembled frame up to next decode/reset/free.
// The network buffer is reused directly when the entire frame is available.
struct TgcPacket {
    enum Kind : uint32_t { Need = 0, Direct, Assembled, Ack, Invalid };
    uint32_t kind, used, offset, value;
    const uint8_t *data;
};
struct TgcRetry { uint32_t kind, failures, allowance, delayMs, timeoutSec, received; };
struct TgcActionPlan { uint32_t next, delayMs, wait; };
struct TgcRoutes { uint32_t flags[4], count; };
struct TgcRouteCursor { uint32_t address, port, wrapped; };
extern "C" {
uint64_t tgc_countdown(int32_t, int64_t, int64_t);
uint64_t tgc_time_parts(int32_t);
bool tgc_curve(float,float,float,float,float*,uint32_t);
TgcDecoder *tgc_decoder_new();
void tgc_decoder_reset(TgcDecoder *);
void tgc_decoder_free(TgcDecoder *);
TgcPacket tgc_decode(TgcDecoder *, uint8_t mode, const uint8_t *, uint32_t);
TgcPrefix tgc_prefix(uint8_t mode, uint32_t size, bool ack, bool encrypted, uint32_t random);
TgcRoutes tgc_routes(uint32_t kind, bool preferV6, bool viaProxy);
TgcRouteCursor tgc_next_address(uint32_t address, uint32_t port, uint32_t count, bool tryPort);
TgcRetry tgc_retry_init(uint32_t kind);
uint32_t tgc_deadline(const TgcRetry *, bool active, bool next, bool slow);
bool tgc_received(TgcRetry *, uint32_t n);
void tgc_useful(TgcRetry *);
bool tgc_lost(TgcRetry *, bool timeout, bool connected, bool received, bool custom, bool force);
TgcActionPlan tgc_retry(TgcRetry *, bool online, bool useful, bool advance, int32_t error, bool primary);
}

struct TgcBitmap { uint8_t *base; uint32_t width, height, stride; };
extern "C" {
uint64_t tgc_countdown(int32_t, int64_t, int64_t);
uint64_t tgc_time_parts(int32_t);
bool tgc_curve(float,float,float,float,float*,uint32_t);
bool tgc_blur(TgcBitmap, int32_t radius, bool small, bool rgb565);
bool tgc_invert_needed(TgcBitmap);
uint32_t tgc_average(TgcBitmap, uint32_t left, uint32_t top, uint32_t right, uint32_t bottom);
bool tgc_enhance(const uint8_t *hsv, uint32_t w, uint32_t h, uint8_t *rgba);
}

extern "C" {
uint64_t tgc_countdown(int32_t, int64_t, int64_t);
uint64_t tgc_time_parts(int32_t);
bool tgc_curve(float,float,float,float,float*,uint32_t);
uint64_t tgc_download_plan(int64_t total, uint32_t flags, uint32_t existing, uint32_t premiumLanes);
bool tgc_schedule(uint64_t *rows, uint32_t count, int32_t max, bool large, bool visible, bool fast);
double tgc_bandwidth(double previous, int64_t age, int64_t bits, int64_t duration);
int32_t tgc_restore_parts(const uint8_t *data, uint32_t length, int64_t size, int64_t onDisk, int64_t *out);
bool tgc_write_parts(const int64_t *pairs, uint32_t count, uint8_t *data);
}
extern "C" int32_t tgc_search_fold(const uint16_t *src, uint32_t n, bool ru, uint16_t *dst);
struct TgcLoan { void *buffer; uint32_t capacity; };
extern "C" TgcLoan tgc_pool_take(uint32_t bytes);
extern "C" bool tgc_pool_recycle(void *buffer, uint32_t capacity);
