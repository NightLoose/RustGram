// SPDX-License-Identifier: GPL-2.0-or-later
//! Parts of the official Telegram for Android client, callable from libtmessages.
//! The C boundary is private. All buffers belong to the caller for a single call,
//! except explicit opaque handles and ownership transfers documented in core.h.
#![deny(unsafe_op_in_unsafe_fn)]
mod badge;
mod broadcast;
mod calls;
mod download;
mod files;
mod flow;
mod framing;
mod grid;
mod media;
mod media_io;
mod network;
mod performance;
mod pixels;
mod pool;
mod search;
mod socket;
mod sound;
mod transport;
mod ui;
mod upload;
mod wire;
