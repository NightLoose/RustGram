// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once
#include "../core.h"
#include <arpa/inet.h>
#include <cerrno>
#include <poll.h>
#include <sys/socket.h>
#include <unistd.h>

static void testLoopback(int family) {
    sockaddr_in v4{};
    v4.sin_family = AF_INET;
    v4.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    sockaddr_in6 v6{};
    v6.sin6_family = AF_INET6;
    v6.sin6_addr = in6addr_loopback;
    const bool ipv6 = family == AF_INET6;
    auto address = ipv6 ? reinterpret_cast<sockaddr*>(&v6) : reinterpret_cast<sockaddr*>(&v4);
    socklen_t n = ipv6 ? sizeof v6 : sizeof v4;
    int listener = socket(family,SOCK_STREAM,0);
    if (ipv6 && listener < 0 && errno == EAFNOSUPPORT) {
        std::cout << "IPv6 unavailable, skipping IPv6 loopback\n";
        return;
    }
    assert(listener >= 0);
    int bound = bind(listener,address,n);
    if (ipv6 && bound < 0 && errno == EADDRNOTAVAIL) {
        close(listener);
        std::cout << "IPv6 loopback disabled, skipping IPv6 loopback\n";
        return;
    }
    assert(bound == 0 && listen(listener,1) == 0);
    assert(getsockname(listener,address,&n) == 0);
    auto tcp = tgc_tcp_new();
    for (int j = 0; j < 2; ++j) {
        const int fd = tgc_tcp_open(tcp,address,n,false);
        assert(fd >= 0);
        pollfd event{fd,POLLOUT,0};
        assert(poll(&event,1,3000) == 1 && !tgc_tcp_error(tcp));
        int peer = accept(listener,nullptr,nullptr);
        assert(peer >= 0);
        uint8_t got[16]{};
        assert(tgc_tcp_read(tcp,got,sizeof got) == -EAGAIN);
        const uint8_t packet[] = {1, 7, 2, 8, 3};
        assert(tgc_tcp_submit(tcp,packet,5,true) == 5);
        assert(!tgc_tcp_pending(tcp) && tgc_tcp_flush(tcp) == 0);
        assert(recv(peer,got,5,MSG_WAITALL) == 5 && !memcmp(got,packet,5));
        assert(send(peer,packet,5,0) == 5);
        event.events = POLLIN;
        assert(poll(&event,1,3000) == 1);
        assert(tgc_tcp_read(tcp,got,sizeof got) == 5 && !memcmp(got,packet,5));
        close(peer);
        assert(poll(&event,1,3000) == 1);
        assert(tgc_tcp_read(tcp,got,sizeof got) == 0);
        tgc_tcp_close(tcp);
    }
    tgc_tcp_free(tcp);
    close(listener);
    std::cout << (ipv6 ? "IPv6" : "IPv4") << " loopback passed twice\n";
}

// C/Rust ABI, independent header construction, split boundaries and a real
// TCP socket on loopback. No account, remote host or message data.
static void transportInterop() {
    auto decoder = tgc_decoder_new();
    for (unsigned mode = 0; mode < 4; ++mode) {
        for (uint32_t words = 1; words <= 1024; ++words) {
            const uint32_t len = words * 4;
            const bool wantAck = (words & 1) != 0;
            const uint32_t random = 0x87654321u + words;
            const uint32_t padding = mode >= 2 ? random % 16 : 0;
            const unsigned width = !mode && words < 127 ? 1 : 4;
            uint32_t value = mode ? len + padding : (width == 1 ? words : words * 256 + 127);
            auto tx = tgc_prefix(mode, len, wantAck, true, random);
            assert(tx.padding == padding && tx.width == width);
            uint32_t expected = value | (wantAck ? (mode ? 0x80000000u : 128u) : 0u);
            for (unsigned byte = 0; byte < width; ++byte)
                assert(tx.bytes[byte] == ((expected >> (byte * 8)) & 255));
            std::vector<uint8_t> bytes(width + len + padding, 0x06);
            for (unsigned byte = 0; byte < width; ++byte)
                bytes[byte] = (value >> (byte * 8)) & 255;
            auto split = 1 + words % (bytes.size() - 1);
            auto f = tgc_decode(decoder, mode, bytes.data(), split);
            assert(f.kind == TgcPacket::Need && f.used == split);
            f = tgc_decode(decoder, mode, bytes.data() + split, bytes.size() - split);
            assert(f.kind == TgcPacket::Assembled && f.used == bytes.size() - split);
            assert(f.offset == width && f.value == len + padding);
            assert(f.data && !memcmp(f.data, bytes.data(), bytes.size()));
            f = tgc_decode(decoder, mode, bytes.data(), bytes.size());
            assert(f.kind == TgcPacket::Direct && f.used == bytes.size() && !f.data);
        }
    }
    tgc_decoder_reset(decoder);
    tgc_decoder_free(decoder);
    auto r = tgc_retry_init(1);
    assert(tgc_deadline(&r, false, false, false) == 12);
    assert(tgc_lost(&r, true, true, false, false, false));
    assert(tgc_deadline(&r, true, false, false) == 6);
    assert(tgc_received(&r, 512*1024));
    assert(tgc_deadline(&r, true, false, false) == 4);
    auto action = tgc_retry(&r, true, false, true, ECONNRESET, true);
    assert(action.next && action.wait && action.delayMs == 100);
    auto routes = tgc_routes(2, true, false);
    assert(routes.count == 4 && routes.flags[0] == 3 && routes.flags[3] == 0);
    assert(tgc_next_address(2,3,3,true).wrapped);
    assert(tgc_network_wake(true,true,1,0) && !tgc_network_wake(true,true,1,1));
    assert(!tgc_network_wake(true,false,1,0) && tgc_network_wake(false,true,0,0));
    assert(!tgc_expired(12000,0,12) && tgc_expired(12001,0,12));

    testLoopback(AF_INET);
    testLoopback(AF_INET6);
    std::cout << "4096 transport vectors, reconnection policy and loopback TCP passed\n";
}
