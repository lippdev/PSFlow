#include "amd_anti_lag.h"

namespace api=AMD::AntiLag2DX12;

struct FakeDriver final : api::IAmdExtAntiLagApi {
    int waits=0, enabled=0, disabled=0, releases=0, ends=0, real=0, generated=0;
    bool failNextWait=false;
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID,void**) override{return E_NOINTERFACE;}
    ULONG STDMETHODCALLTYPE AddRef() override{return 1;}
    ULONG STDMETHODCALLTYPE Release() override{++releases;return 0;}
    HRESULT UpdateAntiLagState(void* data) override{
        if(!data){
            ++waits;
            if(failNextWait){failNextWait=false;return E_FAIL;}
        }else if(static_cast<unsigned*>(data)[1]==1){
            if(static_cast<api::APIData_v1*>(data)->eMode==1)++enabled;
            else ++disabled;
        }else{
            auto flags=static_cast<api::APIData_v2*>(data)->flags;
            if(flags.signalEndOfFrameIdx)++ends;
            if(flags.signalFgFrameType){if(flags.isInterpolatedFrame)++generated;else ++real;}
        }
        return S_OK;
    }
} driver;

int main(){
    psflow::AmdAntiLag session;
    auto initialize=[](api::Context* ctx,ID3D12Device*)->HRESULT{
        ctx->m_pAntiLagAPI=&driver;
        return S_OK;
    };
    session.configure(nullptr,true,false,true,initialize);
    session.beforeSource();
    if(session.active() || driver.waits)return 1;
    session.configure(nullptr,true,true,true,initialize);
    session.beforeSource();session.beforeSource();
    if(!session.active() || driver.waits!=1 || driver.enabled!=1)return 2;
    session.consumeSource();session.rendered();session.beforePresent(true);session.beforePresent(false);
    if(driver.ends!=1 || driver.real!=1 || driver.generated!=1)return 3;
    driver.failNextWait=true;
    session.beforeSource();
    if(session.active() || driver.disabled!=1 || driver.releases!=1)return 4;
    session.configure(nullptr,true,true,true,initialize);session.beforeSource();
    session.configure(nullptr,true,true,false,initialize);
    if(session.active() || driver.disabled!=2 || driver.releases!=2)return 5;
    session.close();
    return driver.releases==2?0:6;
}
