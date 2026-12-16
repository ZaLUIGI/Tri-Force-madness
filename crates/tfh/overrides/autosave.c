/* The save the program asks for, made by the game's own save function from
 * the save manager's update: it gathers the player's progress and writes it
 * only when something changed. */
#include "overrides.h"

/* after travel's words in the same unused stretch of .bss */
#define REQUEST 0x007DBF10u

#define WAITING 1u
#define TAKEN 2u

#define SAVE 0x0054A2C4u
#define COURSE 0x006FE0D0u
#define COURSE_PENDING 0x1Cu
#define COURSE_LOADING 0x34u
#define EVENTS 0x006FEDD0u
#define EVENT_PLAYING 0x60u

/* a stage loading or an event playing, which the program may have missed by a frame */
static int busy(Context *ctx) {
    uint32_t course = mem_read32(ctx, COURSE);
    if (!course || mem_read32(ctx, course + COURSE_PENDING) || mem_read8(ctx, course + COURSE_LOADING))
        return 1;
    uint32_t events = mem_read32(ctx, EVENTS);
    return events && mem_read32(ctx, events + EVENT_PLAYING);
}

static uint32_t save(Context *ctx) {
    ctx->r[15] = SAVE;
    ctx->thumb = 0;
    return recomp_call(ctx);
}

/* taken before the call, as the host may take over partway thru it and nothing after it would run;
 * the program reads the manager's state to learn whether a write started */
RECOMP_OVERRIDE(0x0054B554) {
    uint32_t manager = ctx->r[0], back = ctx->r[14];
    if (mem_read32(ctx, REQUEST) == WAITING && !busy(ctx)) {
        mem_write32(ctx, REQUEST, TAKEN);
        /* asked as the game's own code asks it */
        ctx->r[1] = 1;
        ctx->r[2] = 0;
        CALL(save);
        ctx->r[0] = manager;
        ctx->r[14] = back;
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x0054B554));
}
