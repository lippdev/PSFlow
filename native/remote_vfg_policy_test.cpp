#include "remote_vfg_policy.h"
#include "veyra/engine/FgRecoveryBudget.h"
#include "veyra/engine/LiveGpuScheduler.h"
#include "veyra/engine/PresentationScheduler.h"
#include "veyra/engine/PreviewFrameReadiness.h"
#include <vector>

using namespace psflow;

static_assert(syntheticCutoff(100'000, 80'000, 270'000) == 180'000);
static_assert(syntheticCutoff(240'000, 80'000, 270'000) == 260'000);
static_assert(syntheticCutoff(265'000, 80'000, 270'000) < 265'000);
static_assert(remoteVfgAdmission(true, false, 259'999, 270'000));
static_assert(!remoteVfgAdmission(true, false, 260'000, 270'000));
static_assert(!remoteVfgAdmission(true, true, 200'000, 270'000));
static_assert(!remoteVfgAdmission(false, false, 200'000, 270'000));

int main() {
    using namespace veyra::engine;
    using namespace veyra::pipeline;
    PresentationScheduler timeline;
    timeline.resetPair(1, 500'000, 1'000'000, 167'000);
    const auto firstReal = timeline.deadline(500'000);
    const auto synthetic = timeline.deadline(416'500);
    const auto cutoff = syntheticCutoff(synthetic, 100'000, firstReal);
    if (timeline.expired(416'500, firstReal, 100'000)) return 1;

    LiveGpuScheduler queue;
    BatchFrame generated, real;
    generated.kind = FrameKind::Generated;
    generated.validity = GenerationValidity::Pending;
    std::vector<int> presented;
    unsigned resolveRequests = 0;
    bool dropped = false;
    if (!queue.push([&](int64_t now) -> LiveGpuScheduler::Step {
        if (!dropped) {
            auto state = previewFrameReadiness(generated, false, now >= cutoff, [&] {
                ++resolveRequests;
                return false;
            });
            if (state == PreviewFrameReadiness::Pending) return {LiveGpuScheduler::State::Pending, cutoff};
            if (state != PreviewFrameReadiness::Expired) return {LiveGpuScheduler::State::Failed};
            dropped = true;
        }
        if (now < firstReal) return {LiveGpuScheduler::State::Pending, firstReal};
        if (previewFrameReadiness(real, false, true, [] { return true; }) != PreviewFrameReadiness::Ready)
            return {LiveGpuScheduler::State::Failed};
        presented.push_back(1);
        return {LiveGpuScheduler::State::Complete};
    }, [] {})) return 2;
    if (!queue.push([&](int64_t) -> LiveGpuScheduler::Step {
        presented.push_back(2);
        return {LiveGpuScheduler::State::Complete};
    }, [] {})) return 3;
    queue.advance(synthetic);
    if (queue.wakeAt() != cutoff || dropped || !presented.empty()) return 4;
    queue.advance(cutoff);
    if (queue.wakeAt() != firstReal || !dropped || resolveRequests != 1 || !presented.empty()) return 5;
    queue.advance(firstReal);
    if (queue.failed() || presented != std::vector{1, 2}) return 6;

    veyra::engine::FgCostSettling settling;
    if (settling.observe(false, false, 100'000)) return 7;
    if (!settling.observe(false, true, 200'000)) return 8;
    if (settling.observe(false, true, 300'000)) return 9;
    settling.reset();
    return settling.observe(false, true, 400'000) ? 0 : 10;
}
