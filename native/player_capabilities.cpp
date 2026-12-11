#include "veyra/gfx/D3D12DeviceContext.h"
#include "veyra/gfx/ReflexSession.h"
#include "amd-antilag2/ffx_antilag2_dx12.h"
#include "veyra/gfx/FsrSrBackend.h"
#include "veyra/gfx/FsrFgPresenter.h"
#include "veyra/gfx/XessPresenter.h"
#include "veyra/gfx/AmfFrcBackend.h"
#include "veyra/gfx/RifeDmlBackend.h"
#include "veyra/pipeline/VfgBackend.h"
#include "veyra/guidance/AmdOpticalFlow.h"
#include "veyra/RuntimePaths.h"
#include "veyra/ui/EffectAvailability.h"
#include <filesystem>

// Each bit in a choice mask is the persisted quality.def value.
struct PlayerCapabilities {
    uint32_t fg, sr, nr, reflex, antiLag, hdr, opticalFlow, fsrAa;
    char fsrProvider[96];
};

extern "C" __declspec(dllexport) void portal_capabilities(PlayerCapabilities* out) noexcept {
    if(!out)return;
    *out={};
    try {
        using namespace veyra;
        gfx::D3D12DeviceContext ctx;
        Status status{};
        if(!ctx.initialize({},status))return;
        const auto& adapter=ctx.adapter();
        const auto contains=[&](const wchar_t* name){return adapter.description.find(name)!=std::wstring::npos;};
        ui::EffectGpu gpu{};
        gpu.vendor=adapter.vendorId;
        gpu.rtx=contains(L"RTX");gpu.ampere=contains(L"RTX 30");
        gpu.ada=contains(L"RTX 40")||contains(L"Ada");
        gpu.blackwell=contains(L"RTX 50")||contains(L"Blackwell");
        gpu.rx9000=contains(L"RX 90");
        const auto supported=[&](ui::HardwareEffect effect){return ui::hardwareSupports(effect,gpu);};
        const auto file=[](const std::filesystem::path& path){std::error_code ec;return std::filesystem::is_regular_file(path,ec);};
        const auto nr=runtime::localRuntimeDirectory();
        const auto data=runtime::localDataDirectory();
        const auto external=runtime::applicationRoot()/"framegen/engine";
        const bool next=file(external/"nvngx.dll");
        if(next)out->fg|=1u<<9;
        if(next && file(external/"xess/libxess_fg.dll") && file(external/"xess/libxell.dll"))out->fg|=1u<<11;
        if(file(data/"intel/experimental/libxess_fg.dll") && file(data/"intel/experimental/libxell.dll")){
            gfx::XessPresenter xess;
            if(xess.prepare(ctx.device(),2,false,false,gpu.vendor))out->fg|=1u<<1;
        }
        if(file(nr/"anr/nvngx_dlssg.dll"))out->fg|=1u<<5;
        if(gfx::RifeDmlBackend::runtimeInstalled()){
            gfx::RifeDmlBackend rife;
            if(rife.initialize(ctx.device(),ctx.directQueue(),640,360,DXGI_FORMAT_R8G8B8A8_UNORM,2))out->fg|=1u<<7;
        }
        if(supported(ui::HardwareEffect::Nvidia)){
            out->opticalFlow=1;
            if(file(nr/"nvngx_dlss.dll"))out->sr|=1;
            if(file(nr/"nvngx_vsr.dll"))out->sr|=0x1e;
            if(file(nr/"nvngx_truehdr.dll"))out->hdr=1;
            if(!gpu.blackwell && file(nr/"nr-ampere/nvngx_dlssnr.dll"))out->nr|=1u<<2;
            if(gpu.blackwell && file(nr/"nr-original/nvngx_dlssnr.dll"))out->nr|=1u<<3;
            if(supported(ui::HardwareEffect::Vfg) && pipeline::VfgBackend::runtimeAvailable(nr.wstring()))out->fg|=1u<<4;
            if((gpu.ada||gpu.blackwell) && file(nr/"nvngx_dlssg.dll"))out->fg|=1;
            if((gpu.ada||gpu.blackwell) && next && file(external/"nvngx_dlssg.dll"))out->fg|=1u<<10;
            gfx::ReflexSession reflex;
            out->reflex=reflex.enable(ctx.device(),false,ctx.directQueue());
            reflex.close();
        }
        if(gpu.vendor==0x1002){
            guidance::AmdOpticalFlow flow;
            out->opticalFlow=flow.initialize(ctx.device(),640,360);
            AMD::AntiLag2DX12::Context al{};
            out->antiLag=AMD::AntiLag2DX12::Initialize(&al,ctx.device())==S_OK && al.m_pAntiLagAPI;
            AMD::AntiLag2DX12::DeInitialize(&al);
            if(gfx::AmfFrcBackend::runtimeInstalled()){
                gfx::AmfFrcBackend frc;
                if(frc.initialize(ctx.device(),ctx.directQueue(),640,360,DXGI_FORMAT_R8G8B8A8_UNORM,false))out->fg|=1u<<6;
            }
        }
        // The upscaler can work on other vendors. Let the installed provider decide.
        gfx::FsrSrBackend fsr;
        if(fsr.initialize(ctx.device(),320,180,640,360,false)){
            out->sr|=1u<<5;
            strncpy_s(out->fsrProvider,fsr.providerVersion(),_TRUNCATE);
            fsr.release();
            out->fsrAa=fsr.initialize(ctx.device(),640,360,640,360,false);
        }
        auto fgSupported=[&](bool ml){
            gfx::FsrFgPresenter fg;
            return fg.initializeIndependent(ctx.device(),640,360,DXGI_FORMAT_R8G8B8A8_UNORM,ml);
        };
        if(fgSupported(false))out->fg|=1u<<2;
        if(supported(ui::HardwareEffect::Fsr4) && fgSupported(true))out->fg|=1u<<3;
    }catch(...){/* Keep only features already detected. */}
}
