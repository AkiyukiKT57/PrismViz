#ifndef PRISM_FFI_H
#define PRISM_FFI_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct PrismContext PrismContext;

typedef struct PrismTelemetry {
    float time_sec;
    float duration_sec;
    float beat;
    float bass;
    float mid;
    float treble;
    float agc_gain;
    float vu_left;
    float vu_right;
    int32_t active_lyric_idx;
    bool playing;
    uint32_t preview_width;
    uint32_t preview_height;
} PrismTelemetry;

typedef struct PrismExportProgress {
    bool running;
    uint32_t current_frame;
    uint32_t total_frames;
    bool last_ok;
    bool last_cancelled;
} PrismExportProgress;

// Lifecycle
PrismContext* prism_create(uint32_t preview_width, uint32_t preview_height);
void prism_destroy(PrismContext* ctx);
void prism_free_string(char* s);

// Error message from last failed call (caller must free with prism_free_string; may return NULL)
char* prism_take_last_error(PrismContext* ctx);

// Resize real-time preview target
void prism_resize_preview(PrismContext* ctx, uint32_t width, uint32_t height);

// Scene JSON get/set (exact serde_json serialization of prism_scene::SceneConfig)
char* prism_get_scene_json(PrismContext* ctx);
bool prism_set_scene_json(PrismContext* ctx, const char* scene_json);

// Presets: "glass", "cd", "fluid", "pulse", "retro", "minority", "sky-halo", "editorial".
// Returns updated scene JSON (caller frees) or NULL.
char* prism_apply_preset(PrismContext* ctx, const char* slug);
// Sync cover dominant 4-color palette into current scene. Returns updated scene JSON (caller frees) or NULL.
char* prism_sync_palette(PrismContext* ctx);

// Render a small RGBA thumbnail for a given preset slug using the currently loaded cover art.
// out_rgba must hold at least width * height * 4 bytes.
bool prism_render_preset_thumb(
    PrismContext* ctx,
    const char* slug,
    uint32_t width,
    uint32_t height,
    uint8_t* out_rgba,
    uint32_t buf_bytes
);

// Media loading — returns track info JSON (caller frees) on success, or NULL on error.
// Track info JSON schema:
// {
//   "title": "...", "artist": "...", "album": "...", "format_badge": "...",
//   "duration_sec": 24.0, "reference_rms": 0.18, "source_path": "..." | null,
//   "lyrics": [ { "start_sec": 1.0, "end_sec": 4.9, "text": "...", "translation": "...", "has_words": true } ]
// }
char* prism_load_audio(PrismContext* ctx, const char* path_utf8);
char* prism_load_demo(PrismContext* ctx);
char* prism_get_track_info_json(PrismContext* ctx);

bool prism_load_background(PrismContext* ctx, const char* path_utf8);
void prism_clear_background(PrismContext* ctx);
char* prism_load_cover(PrismContext* ctx, const char* path_utf8); // returns updated scene JSON (palette synced)
char* prism_load_lyrics(PrismContext* ctx, const char* path_utf8); // returns updated track info JSON

// Compute normalized waveform peak envelope (0.0..1.0) across the whole track for timeline display.
// Returns actual number of bins written (up to num_bins).
uint32_t prism_get_waveform_peaks(PrismContext* ctx, uint32_t num_bins, float* out_peaks);

// Playback transport
void prism_set_playing(PrismContext* ctx, bool playing);
void prism_toggle_playing(PrismContext* ctx);
void prism_seek(PrismContext* ctx, float time_sec);
void prism_set_volume(PrismContext* ctx, float volume);

// Render one frame to GPU and copy RGBA8 pixels into out_rgba (must be >= preview_w * preview_h * 4).
// Also writes telemetry into out_telemetry (if non-NULL).
bool prism_render_frame(
    PrismContext* ctx,
    float dt_sec,
    uint8_t* out_rgba,
    uint32_t buf_bytes,
    PrismTelemetry* out_telemetry
);

// High-resolution PNG snapshot export at current playback timestamp.
bool prism_save_snapshot(
    PrismContext* ctx,
    const char* output_path_utf8,
    uint32_t width,
    uint32_t height
);

// Background offline video export.
// settings_json matches prism_export::ExportSettings JSON schema:
// {
//   "width": 1920, "height": 1080, "fps": 60,
//   "codec": "H264Nvenc" | "HevcNvenc" | "Av1Nvenc" | "LibSvtAv1" | "LibAomAv1" | "LibX264" | "LibX265" | "ProRes4444",
//   "rate_control": "Quality" | "Bitrate",
//   "quality": 19, "bitrate_mbps": 18, "av1_speed_preset": 6,
//   "audio_mode": "StreamCopy" | "Aac320k" | "FlacLossless" | "Opus256k",
//   "start_sec": 0.0, "duration_sec": null | 30.0,
//   "output_path": "/path/to/out.mp4"
// }
bool prism_export_video_start(PrismContext* ctx, const char* settings_json);
void prism_export_video_cancel(PrismContext* ctx);
PrismExportProgress prism_export_poll(PrismContext* ctx);
char* prism_export_status_message(PrismContext* ctx);

#ifdef __cplusplus
}
#endif

#endif // PRISM_FFI_H
