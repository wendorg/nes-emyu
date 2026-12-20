#include "nes.h"
#include <assert.h>
#include <stdio.h>

int main(int argc, char **argv) {
    assert(argc == 2);
    FILE *file = fopen(argv[1], "rb");
    assert(file);
    uint8_t data[40977];
    uint32_t size = fread(data, 1, sizeof data, file);
    fclose(file);
    NesMachine *m = NULL;
    assert(nes_load(NULL, size, &m) == NES_NULL);
    assert(nes_load(data, size, &m) == NES_OK);
    NesMachine *saved = m;
    uint64_t frame;
    uint16_t pc;
    uint8_t opcode;
    assert(nes_run_frame(m, &frame, &pc, &opcode) == NES_OK && frame == 1);
    data[0] = 0;
    assert(nes_load(data, size, &m) == NES_HEADER && saved == m);
    assert(nes_run_frame(m, &frame, &pc, &opcode) == NES_OK && frame == 2);
    assert(nes_set_pad(m, 2, 0) == NES_PORT);
    uint32_t n;
    uint8_t sentinel = 123;
    assert(nes_copy_rgba(m, &sentinel, 1, &n) == NES_CAPACITY);
    assert(n == NES_RGBA_BYTES && sentinel == 123);
    assert(nes_copy_pcm(m, NULL, 0, &n) == NES_CAPACITY && n > 0);
    assert(nes_reset(m) == NES_OK);
    assert(nes_copy_pcm(m, NULL, 0, &n) == NES_OK && n == 0);
    assert(nes_destroy(m) == NES_OK);
    assert(nes_destroy(NULL) == NES_NULL);
}
