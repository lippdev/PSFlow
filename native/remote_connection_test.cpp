#include "remote_connection.h"

int main() {
    using namespace veyra::remoteplay;
    psflow::RemoteConnection health;
    SessionInbox::Snapshot s;
    s.state = SessionState::Streaming;
    s.generation = 1;
    s.commonOrigin100ns = 1;
    auto tick = [&](int ms, bool received = true, bool playing = true) {
        const HostTime now = 10'000LL * (ms + 1);
        if (received) s.lastVideo100ns = now;
        health.observe(playing, s, now);
        return health.unstable;
    };
    if (tick(0, false) || tick(10)) return 1;
    // A local decoder/GPU stall can drop frames downstream with healthy ingress.
    s.decodedFps = 0; s.video.dropped = 160;
    if (tick(1010) || tick(1200, false)) return 2;
    if (!tick(1510, false) || !tick(2600) || tick(4510)) return 3;
    s.framesLost = 1;
    if (tick(5510)) return 4;
    s.framesLost = 4;
    if (!tick(6510)) return 5;
    // Sessions can start with the same generation in a fresh inbox.
    ++s.commonOrigin100ns;
    if (tick(6600)) return 6;
    ++s.referenceRecoveryEvents;
    if (!tick(7600)) return 7;
    if (tick(7700, false, false)) return 8;
    if (tick(7800)) return 9;
    s.packetWindow = SessionInbox::PacketWindow{200,1};
    if (tick(8000)) return 10;
    s.packetWindow = SessionInbox::PacketWindow{98,2};
    if (!tick(8100) || tick(11100)) return 11;
    s.state = SessionState::WaitingFirstFrame;
    if (tick(13000, false)) return 12;
    s.state = SessionState::Streaming;
    s.packetWindow.reset();
    if (tick(13100) || tick(13220, false) || tick(13270, false) || tick(13400)) return 13;
    if (!tick(13520, false) || tick(16520)) return 14;
    if (tick(17000, false, false)) return 15;
    s.packetWindow = SessionInbox::PacketWindow{82,4};
    if (tick(24000, false) || tick(24200, false) || !tick(24500, false)) return 16;
    return 0;
}
