// Keeps a trap on the audio thread from ending the program.
//
// The runtime of Blood calls the weak `blood_restore_abnormal_exit` between the report of a trap and
// `_exit`. This one takes its place: on a thread that renders it jumps back out of the render, and
// everywhere else it does nothing, so that the program ends as before. The frames between are left as
// they are, so what `render` worked on is lost and must not be used again.
#include "speakers.h"

#include <pthread.h>
#include <setjmp.h>
#include <string.h>
#include <time.h>

static _Thread_local jmp_buf *g_way_out = NULL;

void blood_restore_abnormal_exit(void) {
    jmp_buf *way_out = g_way_out;
    if (way_out == NULL) return;
    g_way_out = NULL;
    _longjmp(*way_out, 1);
}

bool ts_guarded_render(ts_render render, uint64_t context, float *out, size_t len) {
    jmp_buf here;
    if (_setjmp(here) != 0) {
        memset(out, 0, len * sizeof(float));
        return false;
    }
    g_way_out = &here;
    render(context, out, len);
    g_way_out = NULL;
    return true;
}

enum { MOST_FRAMES = 4096 };

struct drive {
    ts_render render;
    uint64_t context;
    uint32_t frames;
    uint64_t *took;
    size_t blocks;
    size_t done;
};

static uint64_t now_ns(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000000000u + (uint64_t)t.tv_nsec;
}

static void *run_drive(void *argument) {
    struct drive *d = argument;
#ifdef __APPLE__
    pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0);
#endif
    static _Thread_local float out[2 * MOST_FRAMES];
    while (d->done < d->blocks) {
        uint64_t start = now_ns();
        if (!ts_guarded_render(d->render, d->context, out, 2 * (size_t)d->frames)) break;
        d->took[d->done] = now_ns() - start;
        d->done += 1;
    }
    return NULL;
}

size_t ts_speakers_drive(ts_render render, uint64_t context, uint32_t frames, uint64_t *took, size_t blocks) {
    if (frames > MOST_FRAMES) return 0;
    struct drive d = {render, context, frames, took, blocks, 0};
    pthread_t thread;
    if (pthread_create(&thread, NULL, run_drive, &d) != 0) return 0;
    pthread_join(thread, NULL);
    return d.done;
}
