#pragma once
#include <d3d12.h>
#include <format>
#include "veyra/Log.h"
#include "ffx_antilag2_dx12.h"

namespace psflow {
class AmdAntiLag {
    AMD::AntiLag2DX12::Context context_{};
    bool inputPending_=false, confirmed_=false;

    void check(HRESULT hr,const char* operation){
        if(FAILED(hr)){
            veyra::log::warn("anti-lag2",std::format("{} failed hr={:#x}",operation,unsigned(hr)));
            close();
        }
    }
public:
    bool active()const{return confirmed_;}
    void close(){
        if(context_.m_pAntiLagAPI){
            AMD::AntiLag2DX12::Update(&context_,false,0);
            AMD::AntiLag2DX12::DeInitialize(&context_);
        }
        inputPending_=confirmed_=false;
    }
    void configure(ID3D12Device* device,bool requested,bool supportedAdapter,bool ownedPresents,
                   decltype(&AMD::AntiLag2DX12::Initialize) initialize=AMD::AntiLag2DX12::Initialize){
        if(!requested || !supportedAdapter || !ownedPresents){
            close();
            if(requested)veyra::log::info("anti-lag2","unavailable on this adapter or presentation backend");
        }else if(!context_.m_pAntiLagAPI){
            check(initialize(&context_,device),"initialize");
        }
    }
    void beforeSource(){
        if(!context_.m_pAntiLagAPI || inputPending_)return;
        check(AMD::AntiLag2DX12::Update(&context_,true,0),"update");
        if(context_.m_pAntiLagAPI){
            if(!confirmed_)veyra::log::info("anti-lag2","source pacing active");
            inputPending_=confirmed_=true;
        }
    }
    void consumeSource(){inputPending_=false;}
    void rendered(){
        if(confirmed_)check(AMD::AntiLag2DX12::MarkEndOfFrameRendering(&context_),"end of rendering");
    }
    void beforePresent(bool generated){
        if(confirmed_)check(AMD::AntiLag2DX12::SetFrameGenFrameType(&context_,generated),"frame type");
    }
};
}
