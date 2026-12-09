/* Bench/test-only bridge to the vendored xz 5.6 simple filters
 * (external/xz, git submodule at v5.6.4). Upstream keeps every per-ISA
 * converter static, wired through src/liblzma/simple/simple_coder.c; the
 * shim includes the .c files directly so the raw conversion loop is the
 * only thing measured and identity-checked, exactly like the 7-Zip anchor
 * calls Bra*.c one converter at a time. The generic coder's in→out copy
 * and queueing around them is not part of this leg (see the receipt).
 *
 * Compiled by build.rs under --features ffi-anchor only. The library
 * never links it. */

#include "simple_private.h"

#include "x86.c"
#include "arm.c"
#include "armthumb.c"
#include "powerpc.c"
#include "sparc.c"
#include "ia64.c"

/* XZ's per-call state rule (x86_coder_init): fresh filter state is
 * prev_mask = 0, prev_pos = (uint32_t)(-5). One-shot whole-stream calls
 * here start the stream exactly like lzma_simple_coder_init does. */

size_t jz_xz_x86(uint8_t *buf, size_t size, uint32_t now_pos, int is_encoder)
{
	lzma_simple_x86 s;
	s.prev_mask = 0;
	s.prev_pos = (uint32_t)(-5);
	return x86_code(&s, now_pos, is_encoder != 0, buf, size);
}

size_t jz_xz_arm(uint8_t *buf, size_t size, uint32_t now_pos, int is_encoder)
{
	return arm_code(NULL, now_pos, is_encoder != 0, buf, size);
}

size_t jz_xz_armthumb(uint8_t *buf, size_t size, uint32_t now_pos,
		int is_encoder)
{
	return armthumb_code(NULL, now_pos, is_encoder != 0, buf, size);
}

size_t jz_xz_powerpc(uint8_t *buf, size_t size, uint32_t now_pos,
		int is_encoder)
{
	return powerpc_code(NULL, now_pos, is_encoder != 0, buf, size);
}

size_t jz_xz_sparc(uint8_t *buf, size_t size, uint32_t now_pos, int is_encoder)
{
	return sparc_code(NULL, now_pos, is_encoder != 0, buf, size);
}

size_t jz_xz_ia64(uint8_t *buf, size_t size, uint32_t now_pos, int is_encoder)
{
	return ia64_code(NULL, now_pos, is_encoder != 0, buf, size);
}
