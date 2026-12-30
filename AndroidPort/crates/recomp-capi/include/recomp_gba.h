// C interface to the GBA recompiler (librecomp_gba.so).
//
// The player's ROM is translated to C and compiled on the device (libtcc.so, next to this library),
// or comes already compiled from a computer. One game at a time per thread: every call on a handle
// must come from one thread at a time.
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct RcgGame RcgGame;

#define RCG_WIDTH 240
#define RCG_HEIGHT 160
#define RCG_AUDIO_RATE 65536
#define RCG_FPS (16777216.0 / 280896.0)

typedef struct {
	const char* rom;          // path of the player's ROM
	const char* save;         // battery save path, or NULL
	const char* cache_dir;    // private folder for the compiled game, or NULL
	const char* precompiled;  // library compiled on a computer (used only if it matches the ROM), or NULL
	const uint32_t* seeds;    // known code addresses (bit 0 = Thumb), or NULL
	size_t seed_count;
	bool interpret;           // do not compile anything (diagnostics)
	void (*status)(void* user, const char* message);  // progress of the preparation, or NULL
	void* user;
} RcgOptions;

// Loads and prepares a game: up to a minute the first time on a slow device, then cached.
// NULL on failure, with the reason in `error`.
RcgGame* rcg_open(const RcgOptions* options, char* error, size_t error_size);
void rcg_close(RcgGame* game);
void rcg_reset(RcgGame* game);

// Runs one frame. `keys`: 1 = pressed, in KEYINPUT order. `render` false skips the picture only.
bool rcg_frame(RcgGame* game, uint16_t keys, bool render);

// Compare with the interpreter (diagnostics): the same machine goes on either way.
void rcg_set_interpret(RcgGame* game, bool interpret);

// RGB555 (red in the low bits), RCG_WIDTH x RCG_HEIGHT.
const uint16_t* rcg_framebuffer(const RcgGame* game);
// Interleaved stereo samples at RCG_AUDIO_RATE; returns the number of pairs.
size_t rcg_read_audio(RcgGame* game, int16_t* out, size_t max_pairs);

typedef struct {
	const uint8_t *io, *palette, *vram, *oam, *ewram, *iwram;
} RcgMemory;
void rcg_memory(const RcgGame* game, RcgMemory* out);

// Called right before line 0 is drawn; returns true to leave the sprites out of the picture.
void rcg_set_frame_start(RcgGame* game, bool (*callback)(void* user, const RcgMemory* memory), void* user);

bool rcg_save_state(const RcgGame* game, const char* path);
bool rcg_load_state(RcgGame* game, const char* path);
// Writes the battery save if it changed. Also done by rcg_frame and rcg_close.
bool rcg_flush_save(RcgGame* game);

typedef struct {
	bool native, precompiled, cache_hit;
	uint32_t blocks;
	uint64_t native_runs, interpreted, prepare_ms;
} RcgStats;
void rcg_stats(const RcgGame* game, RcgStats* out);

#ifdef __cplusplus
}
#endif
