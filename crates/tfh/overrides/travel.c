/* Travel the program asks for, made by the game's own travel function from
 * the course manager's update, as a door or a talk would. */
#include "overrides.h"

/* past the end of the game's .bss, mapped with it and never used by the game */
#define MAILBOX 0x007DBF00u
#define MAILBOX_STATE MAILBOX
/* where to go, laid out as the travel function wants: course, stage, entrance */
#define MAILBOX_PLACE (MAILBOX + 4)

#define WAITING 1u
#define TAKEN 2u
#define REFUSED 3u

#define TRAVEL 0x005670B8u

#define COURSE_PENDING 0x1Cu
#define COURSE_LOADING 0x34u
#define COURSE_PAUSED 0x37u
/* the update does nothing while this says the scene isn't up, a fade for one */
#define SCENE 0x00700F4Cu
#define SCENE_UP 0x2Cu
#define EVENTS 0x006FEDD0u
#define EVENT_PLAYING 0x60u
#define UI 0x007019A4u
#define TALK_WINDOW 0x34u
#define TALK_STEP 0x8Cu

/* a door, a talk or an event already moving the game, so a travel now would cut into it */
static int busy(Context *ctx, uint32_t course) {
    if (mem_read32(ctx, course + COURSE_PENDING) || mem_read8(ctx, course + COURSE_LOADING) || mem_read8(ctx, course + COURSE_PAUSED))
        return 1;
    uint32_t scene = mem_read32(ctx, SCENE);
    if (!scene || !mem_read32(ctx, scene + SCENE_UP))
        return 1;
    uint32_t events = mem_read32(ctx, EVENTS);
    if (events && mem_read32(ctx, events + EVENT_PLAYING))
        return 1;
    uint32_t ui = mem_read32(ctx, UI);
    uint32_t talk = ui ? mem_read32(ctx, ui + TALK_WINDOW) : 0;
    return talk && mem_read8(ctx, talk + TALK_STEP);
}

static uint32_t travel(Context *ctx) {
    ctx->r[15] = TRAVEL;
    ctx->thumb = 0;
    return recomp_call(ctx);
}

/* the travel goes first: CALL leaves the override when the host takes over partway thru a call,
 * and the update calls far enough that it does, so nothing after it would run */
RECOMP_OVERRIDE(0x005672DC) {
    uint32_t course = ctx->r[0], back = ctx->r[14];
    if (mem_read32(ctx, MAILBOX_STATE) == WAITING && !busy(ctx, course)) {
        /* taken first, so a call the host has to finish isn't made again next frame */
        mem_write32(ctx, MAILBOX_STATE, TAKEN);
        ctx->r[1] = MAILBOX_PLACE;
        CALL(travel);
        if (!ctx->r[0])
            mem_write32(ctx, MAILBOX_STATE, REFUSED);
        ctx->r[0] = course;
        ctx->r[14] = back;
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x005672DC));
}
