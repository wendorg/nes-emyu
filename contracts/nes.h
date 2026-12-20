#ifndef NES_H
#define NES_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
#define NES_ABI_VERSION 1
#define NES_RGBA_BYTES 245760
#define NES_SAMPLE_RATE 48000
typedef struct NesMachine NesMachine;
enum { NES_OK=0, NES_HEADER=1, NES_UNSUPPORTED=2, NES_LENGTH=3,
       NES_PORT=4, NES_FAULT=5, NES_NULL=6, NES_CAPACITY=7, NES_PANIC=8 };
/* One thread per machine. Required pointers must be valid and disjoint.
   Load copies input and writes out only on success. Destroy once.
   Catch panics at entry points. After NES_PANIC only destruction is allowed. */
int32_t nes_load(const uint8_t *rom, uint32_t bytes, NesMachine **out);
int32_t nes_reset(NesMachine *m);
int32_t nes_set_pad(NesMachine *m, uint8_t port, uint8_t mask);
/* Writes frame on success, pc and opcode on NES_FAULT. */
int32_t nes_run_frame(NesMachine *m, uint64_t *frame, uint16_t *pc, uint8_t *opcode);
/* Units are bytes for RGBA and samples for PCM. Always report required
   on success or NES_CAPACITY. No partial writes. NULL dst only for cap=0. */
int32_t nes_copy_rgba(const NesMachine *m, uint8_t *dst, uint32_t cap, uint32_t *required);
int32_t nes_copy_pcm(const NesMachine *m, int16_t *dst, uint32_t cap, uint32_t *required);
int32_t nes_destroy(NesMachine *m);
#ifdef __cplusplus
}
#endif
#endif
