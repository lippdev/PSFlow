#include "remote_connection.h"

int main() {
    using namespace veyra::remoteplay;
    // New and previously paired consoles use HEVC, including after a reconnect.
    if (psflow::sessionCodec(VideoProfile{}.codec, false) != Codec::H265 ||
        psflow::sessionCodec(Codec::H265, false) != Codec::H265 ||
        psflow::sessionCodec(Codec::H265Hdr, false) != Codec::H265Hdr ||
        psflow::sessionCodec(Codec::H265, true) != Codec::H264) return 26;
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

    // The same ingress snapshot supplies the drawer while healthy, stalled, and after reconnect.
    psflow::RemoteConnection link;
    SessionInbox::Snapshot video;
    video.state = SessionState::Streaming;
    video.commonOrigin100ns = 1;
    video.lastVideo100ns = 1;
    video.requestedProfile.bitrateKbps = 30000;
    auto sample = [&](int ms, bool playing = true) {
        return link.observe(playing, video, 1 + 10'000LL * ms);
    };
    if (sample(0) || sample(1000) || link.reception) return 17;
    video.ratesReady = true;
    video.videoMbps = 2.2687;
    video.receivedFps = 60;
    video.decodedFps = 58;
    video.framesLost = 1299;
    video.lastVideo100ns = 20'000'001;
    if (!sample(2000) || !link.reception) return 18;
    const auto good = *link.reception;
    if (good.receivedBps != 2'268'700 || good.limitKbps != 30000 || good.receivedFps != 60 ||
        good.decodedFps != 58 || good.lostFrames != 1299 || sample(2012)) return 19;
    video.videoMbps = video.receivedFps = video.decodedFps = 0;
    if (!sample(3000) || !link.unstable || !link.reception || link.reception->receivedBps ||
        link.reception->receivedFps || link.reception->decodedFps || link.reception->lostFrames != 1299) return 20;
    ++video.commonOrigin100ns;
    video.framesLost = 0;
    video.lastVideo100ns = 30'500'001;
    if (!sample(3050) || link.reception || link.unstable) return 21;
    if (!sample(4050) || !link.reception || link.reception->lostFrames) return 22;
    if (!sample(4060, false) || link.reception || sample(4070, false)) return 23;
    if (sample(4080) || !sample(5080) || !link.reception) return 24;
    video.state = SessionState::WaitingFirstFrame;
    if (!sample(5100) || link.reception) return 25;
    return 0;
}
