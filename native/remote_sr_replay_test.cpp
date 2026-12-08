#include "veyra/engine/EngineController.h"
#include "veyra/Log.h"
#include <chrono>
#include <iostream>
#include <thread>

using namespace veyra;
using namespace std::chrono;

// Uses the live scheduler with a local 1080p60 clip and the packaged RTX Video SR runtime.
int wmain(int argc, wchar_t** argv) {
    if (argc != 3) return 2;
    Logger::instance().setConsoleEnabled(false);
    Logger::instance().openFile(argv[2], false);
    HWND window = CreateWindowExW(WS_EX_NOACTIVATE, L"STATIC", L"PSFlow SR replay", WS_POPUP,
        0, 0, 1150, 680, nullptr, nullptr, GetModuleHandleW(nullptr), nullptr);
    if (!window) return 3;
    engine::EngineController player;
    player.setVolume(0, true);
    engine::EnhancementSettings settings;
    settings.sr = settings.nr = false;
    settings.multiplier = 1;
    settings.videoSrQuality = 2;
    settings.srTarget = pipeline::SrTarget::Qhd;
    auto options = engine::PlayerOptions::from(settings);
    options.captureReplayForTest = true;
    player.open(window, argv[1], options);

    const auto deadline = steady_clock::now() + seconds(60);
    auto until = [&](auto observe) {
        while (steady_clock::now() < deadline) {
            MSG msg;
            while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) DispatchMessageW(&msg);
            if (observe(player.snapshot())) return true;
            std::this_thread::sleep_for(milliseconds(5));
        }
        return false;
    };
    bool ok = until([](const auto& s) { return s.frames >= 12; });
    for (int pass = 0; ok && pass < 2; ++pass) {
        settings = player.snapshot().desired;
        settings.sr = true;
        uint64_t revision = 0, first = 0, advanced = 0;
        bool loading = false;
        ok = player.requestSettings(settings, {}, &revision) && until([&](const auto& s) {
            if (s.captureEnhancementLoading && !s.srActive) {
                const auto presented = s.metrics.flow.counters.realPresented;
                if (!loading) first = presented;
                loading = true;
                advanced = presented >= first ? presented - first : advanced;
            }
            return s.applied.revision == revision && s.srActive && !s.applying && !s.captureEnhancementLoading;
        });
        std::cout << "activation=" << pass + 1 << " applied=" << ok
                  << " rawFramesWhileLoading=" << advanced << std::endl;
        ok = ok && loading && advanced > 0;
        if (ok) ok = until([&](const auto& s) {
            return s.applied.revision == revision && s.metrics.flow.counters.realPresented >= 180;
        });
        settings.sr = false;
        if (ok) ok = player.requestSettings(settings, {}, &revision) && until([&](const auto& s) {
            return s.applied.revision == revision && !s.srActive && !s.applying;
        });
    }
    // Withdraw a request after raw presentation has started and before the worker completes.
    if (ok) {
        uint64_t revision = 0;
        settings.sr = true;
        ok = player.requestSettings(settings, {}, &revision) && until([](const auto& s) {
            return s.captureEnhancementLoading && !s.srActive;
        });
        settings.sr = false;
        if (ok) ok = player.requestSettings(settings, {}, &revision) && until([&](const auto& s) {
            return s.applied.revision == revision && !s.srActive && !s.applying && !s.captureEnhancementLoading;
        });
        std::cout << "cancelledRequestKeptRaw=" << ok << std::endl;
    }
    player.stop();
    // Also start a new session with SR already enabled in the saved settings.
    if (ok) {
        settings.sr = true;
        options = engine::PlayerOptions::from(settings);
        options.captureReplayForTest = true;
        player.open(window, argv[1], options);
        bool rawPresented = false;
        ok = until([&](const auto& s) {
            if (s.captureEnhancementLoading && !s.srActive && s.metrics.flow.counters.realPresented > 0)
                rawPresented = true;
            return s.srActive && !s.captureEnhancementLoading && s.metrics.flow.counters.realPresented > 0;
        }) && rawPresented;
        player.stop();
        std::cout << "startupPresentedRawBeforeSr=" << ok << std::endl;
    }
    DestroyWindow(window);
    return ok ? 0 : 1;
}
