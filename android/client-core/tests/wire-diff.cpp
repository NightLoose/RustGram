// SPDX-License-Identifier: GPL-2.0-or-later
// Built twice: first with pristine upstream tgnet, then with the Rust adapter.
#include "NativeByteBuffer.h"
#include "ByteArray.h"
#include <cassert>
#include <cstdio>
#include <cstring>
#include <random>
#include <string>
#include <vector>

int main() {
    std::mt19937 rng(521231);
    for (uint32_t i=0; i<4096; ++i) {
        auto n=i<512 ? i : rng()%8192;
        std::string text(n, ' ');
        for (auto& c:text) c=static_cast<char>(rng());
        uint32_t first=rng();
        uint64_t second=(uint64_t(rng())<<32)|rng();
        uint8_t raw[6]={0,32,55,121,128,255};
        auto encode=[&](NativeByteBuffer& b){
            b.writeByte(i%256);
            b.writeInt32(static_cast<int32_t>(first));
            b.writeInt64(static_cast<int64_t>(second));
            b.writeBool((i&1)!=0);
            b.writeDouble(i/-37.0);
            b.writeString(text);
            b.writeByteArray(raw,1,5);
        };
        NativeByteBuffer length(true);
        encode(length);
        NativeByteBuffer wire(length.capacity());
        encode(wire);
        assert(wire.position()==length.capacity());
        wire.flip();
        assert(fwrite(wire.bytes(),1,wire.limit(),stdout)==wire.limit());
        bool error=false;
        assert(wire.readByte(&error)==(i&255));
        assert(wire.readUint32(&error)==first);
        assert(wire.readUint64(&error)==second);
        assert(wire.readBool(&error)==bool(i&1));
        assert(wire.readDouble(&error)==i/-37.0);
        assert(wire.readString(&error)==text);
        std::unique_ptr<ByteArray> bytes(wire.readByteArray(&error));
        assert(bytes && bytes->length==5 && !memcmp(bytes->bytes,raw+1,5));
        assert(!error && !wire.hasRemaining());
    }
}
