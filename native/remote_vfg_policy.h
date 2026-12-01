#pragma once
#include <algorithm>
#include <cstdint>

namespace psflow {
constexpr int64_t realPresentLead100ns = 10'000;

constexpr int64_t syntheticCutoff(int64_t due, int64_t grace, int64_t realDue) {
    return std::min(due + grace, realDue - realPresentLead100ns);
}

constexpr bool remoteVfgAdmission(bool upstreamAdmits, bool olderVfgPending,
                                  int64_t predictedReady, int64_t realDue) {
    return upstreamAdmits && !olderVfgPending && predictedReady < realDue - realPresentLead100ns;
}
}
