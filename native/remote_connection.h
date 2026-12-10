#pragma once
#include "veyra/remoteplay/SessionInbox.h"
#include <algorithm>

namespace psflow {
inline veyra::remoteplay::Codec sessionCodec(veyra::remoteplay::Codec saved, bool useAvc) {
    using veyra::remoteplay::Codec;
    if (useAvc) return Codec::H264;
    return saved == Codec::H264 ? Codec::H265 : saved;
}

// Shared with Rust through portal_reception_stats_v1. Rates cover the last second of video.
struct ReceptionStats {
    uint64_t lostFrames, receivedBps;
    uint32_t limitKbps, receivedFps, decodedFps;
};
static_assert(sizeof(ReceptionStats) == 32);

class RemoteConnection {
    using Snapshot = veyra::remoteplay::SessionInbox::Snapshot;
    using Time = veyra::remoteplay::HostTime;
    static constexpr Time second = 10'000'000;
    Time origin_ = 0, started_ = 0, sample_ = 0, lastProblem_ = 0;
    Time gapFrame_ = 0, previousGap_ = 0;
    uint64_t generation_ = 0, lost_ = 0, recovered_ = 0;
    std::optional<veyra::remoteplay::SessionInbox::PacketWindow> previousPackets_;

public:
    bool unstable = false;
    std::optional<ReceptionStats> reception;

    // Notify the drawer once per measurement and when the previous session is cleared.
    bool observe(bool playing, const Snapshot& stream, Time now) {
        using veyra::remoteplay::SessionState;
        bool updated = false;
        if (!playing || stream.state != SessionState::Streaming || !stream.lastVideo100ns) {
            updated = reception.has_value();
            *this = {};
            return updated;
        }
        if (!sample_ || origin_ != stream.commonOrigin100ns || generation_ != stream.generation ||
            stream.framesLost < lost_ || stream.referenceRecoveryEvents < recovered_) {
            updated = reception.has_value();
            *this = {};
            origin_ = stream.commonOrigin100ns;
            generation_ = stream.generation;
            started_ = sample_ = now;
            lost_ = stream.framesLost;
            recovered_ = stream.referenceRecoveryEvents;
            previousPackets_ = stream.packetWindow;
        }
        bool loss = false;
        if (now - sample_ >= second) {
            if (stream.ratesReady) {
                reception = ReceptionStats{
                    stream.framesLost, static_cast<uint64_t>(stream.videoMbps * 1'000'000 + 0.5),
                    stream.requestedProfile.bitrateKbps, static_cast<uint32_t>(stream.receivedFps),
                    static_cast<uint32_t>(stream.decodedFps)
                };
                updated = true;
            }
            loss = stream.framesLost - lost_ >= 2 || stream.referenceRecoveryEvents > recovered_;
            lost_ = stream.framesLost;
            recovered_ = stream.referenceRecoveryEvents;
            sample_ = now;
        }
        // Chiaki resets packet windows. A cached window must not prolong the warning.
        if (const auto& window = stream.packetWindow; window && (!previousPackets_ ||
            window->received != previousPackets_->received || window->lost != previousPackets_->lost)) {
            const double total = double(window->received) + double(window->lost);
            loss |= window->lost >= 2 && double(window->lost) >= total * 0.02;
        }
        previousPackets_ = stream.packetWindow;
        const Time age = now - std::max(started_, stream.lastVideo100ns);
        // Count distinct gaps observed at ingress, even when the stream recovers before 500 ms.
        if (age >= second / 10 && gapFrame_ != stream.lastVideo100ns) {
            loss |= previousGap_ && now - previousGap_ <= 2 * second;
            previousGap_ = now;
            gapFrame_ = stream.lastVideo100ns;
        }
        if (loss || age >= second / 2) lastProblem_ = now;
        unstable = lastProblem_ && now - lastProblem_ < 3 * second;
        return updated;
    }
};
}
