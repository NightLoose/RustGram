// SPDX-License-Identifier: GPL-2.0-or-later
#include "core.h"
#include <jni.h>
#include <limits>
#include <algorithm>
#include <vector>

#define API(name) JNICALL Java_org_telegram_messenger_RustCore_##name

namespace {
// Keep JNI ownership here. Never hold a critical Java array while allocating.
struct ReadLongs {
    JNIEnv *env;
    jlongArray array;
    jsize size;
    jlong *ptr;
    ReadLongs(JNIEnv *e, jlongArray a)
        : env(e), array(a), size(a ? e->GetArrayLength(a) : -1),
          ptr(size > 0 ? e->GetLongArrayElements(a, nullptr) : nullptr) {}
    ~ReadLongs() {
        if (ptr)
            env->ReleaseLongArrayElements(array, ptr, JNI_ABORT);
    }
    ReadLongs(const ReadLongs &) = delete;
    ReadLongs &operator=(const ReadLongs &) = delete;
    bool valid() const { return (size == 0 || ptr) && size % 2 == 0; }
    const int64_t *data() const { return reinterpret_cast<const int64_t *>(ptr); }
};
static_assert(sizeof(jlong) == sizeof(int64_t) && sizeof(jint) == sizeof(int32_t));
} // namespace

extern "C" {
JNIEXPORT jlong API(countdown)(JNIEnv *,jclass,jint n,jlong prev,jlong now) {
    return static_cast<jlong>(tgc_countdown(n,prev,now));
}
JNIEXPORT jlong API(timeParts)(JNIEnv *,jclass,jint seconds) {
    return static_cast<jlong>(tgc_time_parts(seconds));
}
JNIEXPORT jfloatArray API(curve)(JNIEnv *env,jclass,jfloat a,jfloat b,jfloat c,jfloat d) {
    float samples[1025];
    if(!tgc_curve(a,b,c,d,samples,1025))return nullptr;
    auto result=env->NewFloatArray(1025);
    if(result)env->SetFloatArrayRegion(result,0,1025,samples);
    return result;
}
JNIEXPORT jintArray API(dialogOrder)(JNIEnv *e, jclass, jlongArray a, jboolean filter) {
    ReadLongs keys(e, a);
    if (!keys.valid())
        return nullptr;
    auto n = keys.size / 2;
    std::vector<jint> result(n);
    if (!tgc_dialog_order(keys.data(), n, filter, result.data()))
        return nullptr;
    auto order = e->NewIntArray(n);
    if (order && n)
        e->SetIntArrayRegion(order, 0, n, result.data());
    return order;
}

JNIEXPORT jlongArray API(changeRanges)(JNIEnv *e, jclass, jlongArray a, jint op, jlong x, jlong y) {
    ReadLongs in(e, a);
    if (!in.valid() || in.size > std::numeric_limits<jsize>::max() - 2)
        return nullptr;
    std::vector<int64_t> out(in.size + 2);
    auto n = tgc_ranges_change(in.data(), in.size / 2, op, x, y, out.data());
    if (n < 0 || n > in.size / 2 + 1)
        return nullptr;
    auto result = e->NewLongArray(2 * n);
    if (result && n)
        e->SetLongArrayRegion(result, 0, 2 * n, reinterpret_cast<const jlong *>(out.data()));
    return result;
}

JNIEXPORT jlong API(queryRanges)(JNIEnv *e, jclass, jlongArray a, jint op, jlong x, jlong y) {
    ReadLongs in(e, a);
    return in.valid() ? tgc_ranges_query(in.data(), in.size / 2, op, x, y) : -1;
}

JNIEXPORT jlong API(nextFrame)(JNIEnv *, jclass, jint frame, jint count, jint end, jboolean directed,
                               jboolean limited, jint repeat) {
    return static_cast<jlong>(tgc_frame(frame, count, end, directed, limited, repeat));
}
JNIEXPORT jlong API(screenSize)(JNIEnv *, jclass, jint w, jint h) {
    return static_cast<jlong>(tgc_screen(w, h));
}
JNIEXPORT jint API(orientation)(JNIEnv *, jclass, jint angle, jint previous) {
    return tgc_orientation(angle, previous);
}
}

extern "C" JNIEXPORT jfloatArray API(waveform)(JNIEnv *e, jclass, jbyteArray input, jint bars) {
    if (!input || bars <= 0)
        return nullptr;
    auto length = e->GetArrayLength(input);
    auto output = e->NewFloatArray(bars);
    if (!output)
        return nullptr;
    auto bytes = length ? e->GetByteArrayElements(input, nullptr) : nullptr;
    if (length && !bytes)
        return nullptr;
    auto heights = e->GetFloatArrayElements(output, nullptr);
    bool ok = heights && tgc_waveform(reinterpret_cast<const uint8_t *>(bytes), length, heights, bars);
    if (heights)
        e->ReleaseFloatArrayElements(output, heights, ok ? 0 : JNI_ABORT);
    if (bytes)
        e->ReleaseByteArrayElements(input, bytes, JNI_ABORT);
    return ok ? output : nullptr;
}

extern "C" JNIEXPORT jlong API(uploadPlan)(JNIEnv *, jclass, jlong bytes, jlong parts, jboolean big,
                                           jboolean slow) {
    return static_cast<jlong>(tgc_upload_plan(bytes, parts, big, slow));
}
extern "C" JNIEXPORT jint API(uploadCount)(JNIEnv *, jclass, jlong bytes, jint chunk, jboolean big,
                                           jboolean deferred) {
    return tgc_upload_count(bytes, chunk, big, deferred);
}
extern "C" JNIEXPORT jint API(uploadLane)(JNIEnv *e, jclass, jintArray loads, jint n, jint sequence) {
    if (!loads || n < 1 || n > e->GetArrayLength(loads))
        return -1;
    auto data = e->GetIntArrayElements(loads, nullptr);
    if (!data)
        return -1;
    auto lane = tgc_upload_lane(data, n, static_cast<uint32_t>(sequence));
    e->ReleaseIntArrayElements(loads, data, JNI_ABORT);
    return lane;
}

extern "C" JNIEXPORT jintArray API(grid)(JNIEnv *e, jclass, jfloatArray ratios, jint columns, jint width,
                                         jint height, jboolean stretch) {
    if (!ratios || columns < 1)
        return nullptr;
    auto n = e->GetArrayLength(ratios);
    auto result = e->NewIntArray(n);
    if (!result || !n)
        return result;
    auto data = e->GetFloatArrayElements(ratios, nullptr);
    if (!data)
        return nullptr;
    auto out = e->GetIntArrayElements(result, nullptr);
    bool ok = out && tgc_grid(data, n, columns, width, height, stretch, out);
    if (out)
        e->ReleaseIntArrayElements(result, out, ok ? 0 : JNI_ABORT);
    e->ReleaseFloatArrayElements(ratios, data, JNI_ABORT);
    return ok ? result : nullptr;
}

extern "C" JNIEXPORT jint API(tileSample)(JNIEnv *, jclass, jint w, jint h, jint target) {
    return tgc_tile_sample(w, h, target);
}
extern "C" JNIEXPORT jlong API(tileRect)(JNIEnv *, jclass, jint w, jint h, jint target) {
    return static_cast<jlong>(tgc_tile_rect(w, h, target));
}
extern "C" JNIEXPORT jlong API(frameStats)(JNIEnv *e, jclass, jintArray histogram, jlong ms) {
    jint bins[251];
    if (!histogram || e->GetArrayLength(histogram) != 251)
        return 0;
    e->GetIntArrayRegion(histogram, 0, 251, bins);
    return e->ExceptionCheck() ? 0 : static_cast<jlong>(tgc_frame_stats(bins, 251, ms));
}

extern "C" JNIEXPORT jlong API(downloadPlan)(JNIEnv *, jclass, jlong total, jint flags, jint current, jint lanes) {
    return static_cast<jlong>(tgc_download_plan(total, flags, current, lanes));
}
extern "C" JNIEXPORT jdouble API(bandwidth)(JNIEnv *, jclass, jdouble previous, jlong age, jlong bits, jlong ms) {
    return tgc_bandwidth(previous, age, bits, ms);
}
extern "C" JNIEXPORT jboolean API(scheduleDownloads)(JNIEnv *e, jclass, jlongArray rows, jint n, jint limit,
                                                     jboolean large, jboolean visible, jboolean fast) {
    if (!rows || n < 0 || n > e->GetArrayLength(rows)) return false;
    if (!n) return true;
    auto buffer = e->GetLongArrayElements(rows, nullptr);
    if (!buffer) return false;
    bool ok = tgc_schedule(reinterpret_cast<uint64_t *>(buffer), n, limit, large, visible, fast);
    e->ReleaseLongArrayElements(rows, buffer, ok ? 0 : JNI_ABORT);
    return ok;
}
extern "C" JNIEXPORT jlongArray API(restoreParts)(JNIEnv *e, jclass, jbyteArray input, jlong size, jlong disk) {
    if (!input) return nullptr;
    auto n = e->GetArrayLength(input);
    if (n % 16 || n > 16 * 1048576) return nullptr;
    std::vector<int64_t> out(n / 8);
    auto p = n ? e->GetByteArrayElements(input, nullptr) : nullptr;
    if (n && !p) return nullptr;
    auto count = tgc_restore_parts(reinterpret_cast<const uint8_t *>(p), n, size, disk, out.data());
    if (p) e->ReleaseByteArrayElements(input, p, JNI_ABORT);
    if (count < 0 || count > n / 16) return nullptr;
    auto result = e->NewLongArray(count * 2);
    if (result && count) e->SetLongArrayRegion(result, 0, count * 2, reinterpret_cast<const jlong *>(out.data()));
    return result;
}
extern "C" JNIEXPORT jbyteArray API(writeParts)(JNIEnv *e, jclass, jlongArray input) {
    ReadLongs pairs(e, input);
    if (!pairs.valid() || pairs.size > 2 * 1048576) return nullptr;
    auto result = e->NewByteArray(4 + 8 * pairs.size);
    if (!result) return nullptr;
    auto p = e->GetByteArrayElements(result, nullptr);
    if (!p) return nullptr;
    const bool ok = tgc_write_parts(pairs.data(), pairs.size / 2, reinterpret_cast<uint8_t *>(p));
    e->ReleaseByteArrayElements(result, p, ok ? 0 : JNI_ABORT);
    return ok ? result : nullptr;
}

extern "C" JNIEXPORT jstring API(searchFold)(JNIEnv *env, jclass, jstring text, jboolean ru) {
    if (!text) return nullptr;
    jsize len = env->GetStringLength(text);
    if (!len || len > std::numeric_limits<jsize>::max() / 3) return text;
    const jchar *p = env->GetStringChars(text, nullptr);
    if (!p) return nullptr;
    jchar local[384];
    std::vector<jchar> longText;
    if (len > 128) longText.resize(static_cast<size_t>(len) * 3);
    jchar *dst = len <= 128 ? local : longText.data();
    int n = tgc_search_fold(p, len, ru, dst);
    bool unchanged = n == len && std::equal(p, p + len, dst);
    env->ReleaseStringChars(text, p);
    if (n < 0) return nullptr;
    return unchanged ? text : env->NewString(dst, n);
}

extern "C" JNIEXPORT jstring API(badge)(JNIEnv *env, jclass, jstring input, jint color, jint icon) {
    if (!input) return nullptr;
    const jsize length = env->GetStringLength(input);
    if (length > 50) return nullptr;
    jchar in[50]{}, out[50]{};
    if (length) env->GetStringRegion(input, 0, length, in);
    if (env->ExceptionCheck()) return nullptr;
    const int32_t n = tgc_badge(in, length, color, icon, out, 50);
    return n >= 2 && n <= 50 ? env->NewString(out, n) : nullptr;
}

extern "C" JNIEXPORT jlong API(tagTarget)(JNIEnv *env, jclass, jstring text) {
    if (!text) return 0;
    const jsize len = env->GetStringLength(text);
    if (len < 1 || len > 16) return 0;
    jchar units[16];
    env->GetStringRegion(text, 0, len, units);
    if (env->ExceptionCheck()) return 0;
    return tgc_tag_target(units, static_cast<uint32_t>(len));
}
