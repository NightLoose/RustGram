// SPDX-License-Identifier: GPL-2.0-or-later
#include <cassert>
#include <cstdint>
#include <cstring>
#include <iostream>
#include <memory>
#include <string>
#include <vector>
#include "NativeByteBuffer.h"
#include "ByteArray.h"
#include "BuffersStorage.h"
#include "ByteStream.h"
#include "DownloadRequestBudget.h"
#include "transport.h"

static void exercise(NativeByteBuffer &b, const std::string &text) {
    b.writeInt32(-203);
    b.writeInt64(INT64_MIN + 741);
    b.writeBool(true);
    b.writeBool(false);
    b.writeDouble(-1234.125);
    b.writeByte(0x82);
    b.writeString(text);
}

int main() {
    transportInterop();
    bool error = false;
    for (uint32_t n = 0; n < 1030; n++) {
        std::string text(n, 'x');
        for (uint32_t i = 0; i < n; ++i)
            text[i] = static_cast<char>(i);
        NativeByteBuffer size(true);
        exercise(size, text);
        NativeByteBuffer packet(size.capacity());
        exercise(packet, text);
        assert(packet.position() == packet.capacity());
        packet.flip();
        assert(packet.readInt32(&error) == -203);
        assert(packet.readInt64(&error) == INT64_MIN + 741);
        assert(packet.readBool(&error));
        assert(!packet.readBool(&error));
        assert(packet.readDouble(&error) == -1234.125);
        assert(packet.readByte(&error) == 0x82);
        auto start = packet.position();
        assert(packet.readString(&error) == text);
        packet.position(start);
        std::unique_ptr<NativeByteBuffer> view(packet.readByteBuffer(false, &error));
        assert(view && view->limit() == n && !memcmp(view->bytes(), text.data(), n));
        packet.position(start);
        auto copy = packet.readByteBuffer(true, &error);
        assert(copy && copy->limit() == n && !memcmp(copy->bytes(), text.data(), n));
        copy->reuse();
        assert(!error && !packet.hasRemaining());
    }
    NativeByteBuffer shortBuffer(6u);
    shortBuffer.writeString("test", &error);
    assert(error && !shortBuffer.position());
    shortBuffer.writeInt32(12, &error);
    assert(error && shortBuffer.position() == 4);
    shortBuffer.flip();
    error = false;
    assert(shortBuffer.readString(&error).empty());
    assert(error && !shortBuffer.position());
    DownloadRequestBudget budget(false);
    budget.account(3, true, 1024 * 1024);
    assert(budget.acquire(3, true, 1024 * 1024));
    assert(!budget.acquire(3, true, 1));
    assert(budget.acquire(3, false, 100));
    assert(budget.acquire(3, true, 0));

    ByteStream queue;
    for (uint32_t n = 0; n < 1024; ++n) {
        auto buffer = BuffersStorage::getInstance().getFreeBuffer(4u);
        buffer->writeInt32(n);
        buffer->flip();
        queue.append(buffer);
    }
    std::vector<uint8_t> result;
    while (queue.hasData()) {
        NativeByteBuffer part(13u);
        queue.get(&part);
        uint32_t n = std::min(part.position(), 7u);
        assert(n > 0);
        result.insert(result.end(), part.bytes(), part.bytes() + n);
        queue.discard(n);
    }
    assert(result.size() == 4096);
    NativeByteBuffer check(result.data(), static_cast<uint32_t>(result.size()));
    error = false;
    for (int i = 0; i < 1024; ++i)
        assert(check.readInt32(&error) == i);
    assert(!error);
    std::cout
        << "tgnet C++ to Rust: 1030 wire round trips, short buffers, budget and partial writes passed\n";
}
