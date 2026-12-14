<div align="center">

# RustGram

**An unofficial Telegram client for Android with selected components in Rust**

[**Telegram channel ↗**](https://t.me/RustGramZXC) · [Port details (RU)](docs/PORT.md) · [Testing (RU)](docs/TESTING.md) · [Русский](README.md)

</div>

**[R8 source](android/) · [Build instructions (RU)](android/README_RU.md#сборка) · [Test results](android/R8-TESTS.txt)**

APK distribution is limited to project administrators. To build your own client, use [your own Telegram API ID](https://core.telegram.org/api/obtaining_api_id). Keep credentials and signing keys out of Git.

RustGram builds on [Telegram for Android 13.4.6](https://github.com/TelegramMessenger/Telegram-Android/tree/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7). We are moving parts of the client to Rust and comparing the results with the original code. The app keeps Telegram’s Android interface and navigation.

## What runs in Rust

| Area | Work handled by Rust |
| --- | --- |
| Chats | Sorts conversations by folder, pinned position and draft date |
| File transfers | Tracks missing byte ranges, calculates upload chunks and selects connections |
| Media | Lays out the gallery grid, advances sticker frames and computes voice message waveforms |
| Calls | Coordinates broadcast and speaker modes, processes audio levels and calculates camera orientation |
| Networking | Reads and writes basic TL types, queues outgoing data and tracks duplicate messages and acknowledgements |

The Android UI and WebRTC media stack remain in place. The app also uses Java, Kotlin and C++.

## What we have verified

All 29 Rust tests and 16 upstream call coordination tests passed. In 4,096 serialization cases, the Rust port produced the same bytes as the original implementation.

On-device testing still needs to cover sign-in, calls, large transfers and scrolling. There are no measured performance or battery life results yet.

## Get involved

- [Follow the Telegram channel](https://t.me/RustGramZXC)
- [Report a bug](https://github.com/NightLoose/RustGram/issues/new?template=bug_report.md)
- [Suggest a feature](https://github.com/NightLoose/RustGram/issues/new?template=feature_request.md)

RustGram is an independent project. Telegram does not publish or support this build.
