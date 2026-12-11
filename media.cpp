#include "veyra/engine/EngineController.h"
#include "veyra/remoteplay/ProfileStore.h"
#include "veyra/remoteplay/ControllerInput.h"
#include "veyra/remoteplay/Discovery.h"
#include "veyra/source/RemotePlaySource.h"
#include <format>
#include "veyra/Log.h"
#include <chiaki/regist.h>
#include <chiaki/log.h>
#include <CommCtrl.h>
#include <atomic>
using namespace veyra;
#define API extern "C" __declspec(dllexport)
#include "cadence.h"
#include "native/remote_connection.h"
struct Player {
    HWND parent, video, panel=nullptr;
    ULONGLONG lastSample=0, lastOverlayCheck=0;
    uint64_t loginPinRequest=0;
    bool panelWanted=false, panelToast=false, panelWarning=false;
    int panelTop=0, panelBottom=0;
    bool stretch=false;
    uint64_t viewSession=0;
    engine::EngineController engine;
    engine::EnhancementSettings quality;
    psflow::RemoteConnection connection;
    remoteplay::ControllerInput pad;
    bool padStarted=false, externalFg=false, detached=false;
    bool reflexRequested=false, antiLagRequested=false;
    explicit Player(HWND window):parent(window),video(CreateWindowExW(0,L"STATIC",nullptr,
        WS_CHILD|WS_CLIPSIBLINGS,0,0,1,1,window,nullptr,GetModuleHandleW(nullptr),nullptr)) {}
    ~Player(){portal_cancel_measure();engine.stop();pad.stop();if(video)DestroyWindow(video);}
};
API void portal_stretch(Player* p,bool enabled){
    p->stretch=enabled;
    auto view=p->engine.previewView();
    view.mode=enabled?3:0;
    p->engine.previewView(view);
}
API Player* portal_new(HWND window,const wchar_t* logPath) noexcept {
    auto& logger=Logger::instance();
    logger.setConsoleEnabled(false);
    logger.setRotation(8ull<<20,32ull<<20);
    if(logPath)logger.openFile(logPath,true);
    try {
        // GPUI paints the parent HWND. Leave the child video rectangle to DXGI.
        SetWindowLongPtrW(window,GWL_STYLE,GetWindowLongPtrW(window,GWL_STYLE)|WS_CLIPCHILDREN);
        auto p=std::make_unique<Player>(window);
        return p->video?p.release():nullptr;
    }catch(...){return nullptr;}
}
API void portal_free(Player* p){delete p;}
// The Rust registration worker polls this Chiaki callback and owns the timeout.
struct Registration {
    ChiakiRegist handle{};
    ChiakiLog log{};
    remoteplay::NativeConnectRequest saved;
    std::array<uint8_t,6> mac{};
    std::atomic<int> result{0};
    static void completed(ChiakiRegistEvent* e,void* user) noexcept {
        auto& r=*static_cast<Registration*>(user);
        if(!e || e->type!=CHIAKI_REGIST_EVENT_TYPE_FINISHED_SUCCESS || !e->registered_host){
            r.result.store(-2);return;
        }
        auto& h=*e->registered_host;
        memcpy(r.mac.data(),h.server_mac,r.mac.size());
        memcpy(r.saved.credentials.registrationKey.data(),h.rp_regist_key,16);
        memcpy(r.saved.credentials.sessionKey.data(),h.rp_key,16);
        r.result.store(1);
    }
};
API Registration* portal_pair_start(const char* host,const unsigned char* account,unsigned pin) noexcept {
    try {
        if(!remoteplay::validHost(host)||pin>99999999||!remoteplay::initializeChiaki().ok)return nullptr;
        auto r=std::make_unique<Registration>();
        r->saved.host=host;memcpy(r->saved.credentials.accountId.data(),account,8);
        chiaki_log_init(&r->log,0,nullptr,nullptr);
        ChiakiRegistInfo info{};info.target=CHIAKI_TARGET_PS5_1;info.host=r->saved.host.c_str();info.pin=pin;
        memcpy(info.psn_account_id,account,8);
        if(chiaki_regist_start(&r->handle,&r->log,&info,Registration::completed,r.get())!=CHIAKI_ERR_SUCCESS)return nullptr;
        return r.release();
    }catch(...){return nullptr;}
}
API int portal_pair_status(Registration* r){return r->result.load();}
API bool portal_pair_finish(Registration* r,const wchar_t* profile) noexcept {
    std::unique_ptr<Registration> owner(r);
    chiaki_regist_stop(&r->handle);chiaki_regist_fini(&r->handle);
    try{
        if(!profile||r->result.load()!=1)return false;
        for(auto b:r->mac)r->saved.consoleId+=std::format("{:02x}",b);
        if(r->saved.consoleId=="000000000000")r->saved.consoleId.clear();
        return remoteplay::saveProfile(profile,r->saved);
    }catch(...){return false;}
}
static int openSession(Player* p,const wchar_t* profile,bool wake,uint32_t bitrateKbps,
                       std::optional<std::pair<uint32_t,uint32_t>> video) noexcept {
    try {auto saved=remoteplay::loadProfile(profile);if(!saved)return -1;
        if(wake)return remoteplay::wakeLocalPs5(*saved).ok?0:-2;
        if(video){
            const auto [height,codec]=*video;
            if((height!=720 && height!=1080) || codec>2)return -4;
            saved->video.width=height==720?1280:1920;
            saved->video.height=height;
            saved->video.codec=static_cast<remoteplay::Codec>(codec);
        }else{
            wchar_t codec[5]{};
            const bool useAvc=GetEnvironmentVariableW(L"PSFLOW_VIDEO_CODEC",codec,5)==4 &&
                              _wcsicmp(codec,L"h264")==0;
            saved->video.codec=psflow::sessionCodec(saved->video.codec,useAvc);
        }
        saved->video.bitrateKbps=bitrateKbps;
        if(saved->video.validate())return -4;
        source::RemotePlayConnectDesc desc;desc.request=std::move(*saved);
        p->loginPinRequest=0;
        if(!p->padStarted)p->padStarted=p->pad.start();
        p->engine.openRemotePlay(p->video,std::move(desc),engine::PlayerOptions::from(p->quality));
        return 0;
    }catch(...){return -3;}
}
API void portal_event(const char* event){if(event)log::info("session-ui",event);}
API int portal_open(Player* p,const wchar_t* profile,bool wake,uint32_t bitrateKbps) noexcept {
    return openSession(p,profile,wake,bitrateKbps,std::nullopt);
}
API int portal_open_video(Player* p,const wchar_t* profile,bool wake,uint32_t bitrateKbps,
                          uint32_t height,uint32_t codec) noexcept {
    return openSession(p,profile,wake,bitrateKbps,std::pair{height,codec});
}
static LRESULT CALLBACK panelFrame(HWND panel,UINT msg,WPARAM wp,LPARAM lp,UINT_PTR id,DWORD_PTR){
    if(msg==WM_NCCALCSIZE)return 0;
    if(msg==WM_NCHITTEST && (GetWindowLongPtrW(panel,GWL_EXSTYLE)&WS_EX_TRANSPARENT))return HTTRANSPARENT;
    if(msg==WM_NCDESTROY)RemoveWindowSubclass(panel,panelFrame,id);
    return DefSubclassProc(panel,msg,wp,lp);
}
API void portal_attach_panel(Player* p,HWND panel){
    p->panel=panel;
    SetWindowSubclass(panel,panelFrame,1,0);
    SetWindowLongPtrW(panel,GWL_STYLE,WS_POPUP|WS_CLIPCHILDREN);
    SetWindowLongPtrW(panel,GWL_EXSTYLE,(GetWindowLongPtrW(panel,GWL_EXSTYLE)|WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE)&~WS_EX_APPWINDOW);
    SetWindowLongPtrW(panel,GWLP_HWNDPARENT,reinterpret_cast<LONG_PTR>(p->parent));
    SetWindowPos(panel,nullptr,0,0,0,0,SWP_FRAMECHANGED|SWP_NOSIZE|SWP_NOMOVE|SWP_NOACTIVATE|SWP_NOZORDER|SWP_HIDEWINDOW);
}
static void placePanel(Player* p,bool wanted,int width,int height,int top,int bottom,int edge){
    p->panelTop=top;
    p->panelBottom=bottom;
    if(!p->panel)return;
    // Zero is the interactive drawer. The feedback row is 48 DIPs and the network row is 38.
    const bool toast=height>0&&!edge;
    const bool warning=toast&&height!=48;
    if(toast!=p->panelToast){
        auto style=GetWindowLongPtrW(p->panel,GWL_EXSTYLE);
        SetWindowLongPtrW(p->panel,GWL_EXSTYLE,toast?style|WS_EX_TRANSPARENT:style&~WS_EX_TRANSPARENT);
        p->panelToast=toast;
    }
    const auto front=GetForegroundWindow();
    const bool focused=front==p->parent||front==p->video||front==p->panel;
    wanted=wanted&&focused&&!IsIconic(p->parent);
    if(wanted!=p->panelWanted){
        p->panelWanted=wanted;
        log::info("session-ui",wanted?"overlay=visible":"overlay=hidden");
    }
    const bool visible=IsWindowVisible(p->panel);
    if(!wanted){if(visible)ShowWindow(p->panel,SW_HIDE);return;}
    RECT client{},old{};POINT origin{};
    GetClientRect(p->parent,&client);ClientToScreen(p->parent,&origin);
    const int dpi=GetDpiForWindow(p->parent);
    auto scale=[dpi](int v){return MulDiv(v,dpi,96);};
    int w=std::clamp<int>(scale(width),1,std::max<LONG>(1,client.right));
    const int stageTop=scale(top);
    const int stageHeight=client.bottom-stageTop-scale(bottom);
    const int h=std::max(1,height>0?std::min(scale(height),stageHeight):stageHeight);
    int x=origin.x, y=origin.y+stageTop;
    if(edge){
        const int inset=scale(8);
        x+=std::max<int>(0,client.right-w-inset);
        y+=edge==1?inset:std::max<int>(0,stageHeight-h-inset);
    }
    if(warning){
        RECT video{};
        if(GetWindowRect(p->video,&video)){
            const int inset=scale(8);
            x=video.left+inset;y=video.top+inset;
            w=std::min(w,std::max<int>(1,video.right-x-inset));
        }
    }
    GetWindowRect(p->panel,&old);
    bool resized=old.right-old.left!=w||old.bottom-old.top!=h;
    bool raise=!visible;
    // A rebuilt FG output may have appeared above the panel.
    if(!raise&&!toast){POINT point{x+w/2,y+scale(12)};HWND hit=WindowFromPoint(point);raise=hit&&GetAncestor(hit,GA_ROOT)!=p->panel;}
    if(!raise&&warning&&p->detached&&GetTickCount64()-p->lastOverlayCheck>=250){
        // Hit testing skips the generator's click-through window. Check its place in the Z order.
        p->lastOverlayCheck=GetTickCount64();
        RECT video{};GetWindowRect(p->video,&video);
        for(auto above=GetWindow(p->panel,GW_HWNDPREV);above;above=GetWindow(above,GW_HWNDPREV)){
            RECT bounds{};
            if(IsWindowVisible(above)&&(GetWindowLongPtrW(above,GWL_EXSTYLE)&WS_EX_TRANSPARENT)&&
               GetWindowRect(above,&bounds)&&EqualRect(&video,&bounds)){raise=true;break;}
        }
    }
    const bool rounded=warning||edge;
    if(resized||rounded!=p->panelWarning){
        HRGN region=rounded?CreateRoundRectRgn(0,0,w+1,h+1,scale(12),scale(12)):nullptr;
        if(!SetWindowRgn(p->panel,region,FALSE)&&region)DeleteObject(region);
        p->panelWarning=rounded;
    }
    if((raise||resized||old.left!=x||old.top!=y) &&
       !SetWindowPos(p->panel,HWND_TOPMOST,x,y,w,h,SWP_NOACTIVATE|(raise?0:SWP_NOZORDER)))return;
    if(!visible)ShowWindow(p->panel,SW_SHOWNA);
}
API void portal_panel_stage(Player* p,bool wanted,int width,int height,int top,int bottom){
    placePanel(p,wanted,width,height,top,bottom,0);
}
API void portal_floating_panel(Player* p,int edge,int width,int height){
    placePanel(p,true,width,height,0,0,edge);
}

API void portal_panel(Player* p,bool wanted,int width,int height){
    portal_panel_stage(p,wanted,width,height,0,0);
}
API HWND portal_capture_window(Player* p){
    return p->detached && IsWindowVisible(p->video) && !IsIconic(p->parent) ? p->video : nullptr;
}
API bool portal_preview(Player* p,const wchar_t* file) noexcept {
    try {p->engine.open(p->video,file,engine::PlayerOptions::from(p->quality));return true;}
    catch(...){return false;}
}
API bool portal_pause(Player* p,bool paused) noexcept {
    try {
        const auto playing=p->engine.snapshot().transport;
        if(playing!=engine::TransportState::Playing&&playing!=engine::TransportState::Paused)return false;
        p->engine.pause(paused);
        return true;
    } catch(...) {return false;}
}
API void portal_stop(Player* p){p->engine.stop();p->pad.stop();p->padStarted=false;}
// Logical client coordinates work for both the DXGI child and the owned capture window.
API int portal_pointer_x(Player* p){
    HWND front=GetForegroundWindow();
    POINT pt{};RECT r{};
    if((front!=p->parent && front!=p->video && front!=p->panel) || IsIconic(p->parent) ||
       !GetCursorPos(&pt) || !ScreenToClient(p->parent,&pt) || !GetClientRect(p->parent,&r) ||
       !PtInRect(&r,pt))return -1;
    const int dpi=GetDpiForWindow(p->parent);
    if(pt.y<MulDiv(p->panelTop,dpi,96)||pt.y>=r.bottom-MulDiv(p->panelBottom,dpi,96))return -1;
    return MulDiv(pt.x,96,dpi);
}
API int portal_player_edge(Player* p,int previous){
    POINT pt{};RECT r{};
    if(portal_pointer_x(p)<0 || !GetCursorPos(&pt) || !ScreenToClient(p->parent,&pt) ||
       !GetClientRect(p->parent,&r))return 0;
    const int dpi=GetDpiForWindow(p->parent);
    if(pt.y<MulDiv(previous==1?60:16,dpi,96))return 1;
    if(r.bottom-pt.y<=MulDiv(previous==2?60:16,dpi,96))return 2;
    return 0;
}
struct VideoViewport {int x,y,width,height;};
static int tickPresentation(Player* p,int sidebar,bool show,const VideoViewport* viewport){
    // Windows Graphics Capture requires a top-level HWND. Keep the DXGI surface and its
    // owner, but present the video as a borderless owned window while external capture is active.
    const bool detach=p->externalFg && viewport==nullptr;
    if(detach != p->detached){
        ShowWindow(p->video,SW_HIDE);
        if(detach){
            SetParent(p->video,nullptr);
            SetWindowLongPtrW(p->video,GWL_STYLE,WS_POPUP|WS_CLIPSIBLINGS);
            SetWindowLongPtrW(p->video,GWLP_HWNDPARENT,reinterpret_cast<LONG_PTR>(p->parent));
            SetWindowLongPtrW(p->video,GWL_EXSTYLE,WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE);
        }else{
            SetWindowLongPtrW(p->video,GWLP_HWNDPARENT,0);
            SetWindowLongPtrW(p->video,GWL_STYLE,WS_CHILD|WS_CLIPSIBLINGS);
            SetWindowLongPtrW(p->video,GWL_EXSTYLE,0);
            SetParent(p->video,p->parent);
        }
        SetWindowPos(p->video,nullptr,0,0,0,0,SWP_FRAMECHANGED|SWP_NOSIZE|SWP_NOMOVE|SWP_NOACTIVATE|SWP_NOZORDER);
        p->detached=detach;
    }
    RECT r{};GetClientRect(p->parent,&r);RECT rect{};GetWindowRect(p->video,&rect);
    POINT origin{rect.left,rect.top};ScreenToClient(p->parent,&origin);
    auto x=MulDiv(p->detached?0:sidebar,GetDpiForWindow(p->parent),96);
    int y=0;
    auto w=std::max<LONG>(1,r.right-x),h=std::max<LONG>(1,r.bottom);
    if(viewport){
        const auto dpi=GetDpiForWindow(p->parent);
        auto scale=[dpi](int value){return MulDiv(value,dpi,96);};
        x=std::clamp<int>(scale(viewport->x),0,std::max<LONG>(0,r.right-1));
        y=std::clamp<int>(scale(viewport->y),0,std::max<LONG>(0,r.bottom-1));
        w=std::clamp<LONG>(scale(viewport->width),1,std::max<LONG>(1,r.right-x));
        h=std::clamp<LONG>(scale(viewport->height),1,std::max<LONG>(1,r.bottom-y));
    }
    if((!viewport||(show&&!IsIconic(p->parent)))&&
       (origin.x!=x||origin.y!=y||rect.right-rect.left!=w||rect.bottom-rect.top!=h)){
        POINT at{x,y};if(p->detached)ClientToScreen(p->parent,&at);
        SetWindowPos(p->video,nullptr,at.x,at.y,w,h,SWP_NOACTIVATE|SWP_NOZORDER);
    }
    show=show&&!IsIconic(p->parent);
    if(bool(IsWindowVisible(p->video))!=show)ShowWindow(p->video,show?SW_SHOWNA:SW_HIDE);
    if(p->padStarted){auto front=GetForegroundWindow();bool focused=front==p->parent||front==p->video||front==p->panel;p->engine.remotePlayController(p->pad.poll(focused));p->pad.feedback(p->engine.remotePlayFeedback(),focused);}
    auto state=p->engine.snapshot();
    if(p->viewSession!=state.sessionId){
        p->viewSession=state.sessionId;
        if(p->stretch)portal_stretch(p,true);
    }
    const bool wasUnstable=p->connection.unstable;
    const bool receptionUpdated=p->connection.observe(state.remotePlay && state.transport==engine::TransportState::Playing,
        state.remoteStream,remoteplay::monotonic100ns());
    if(wasUnstable!=p->connection.unstable)
        log::info("remoteplay-link",std::format("unstable={} lostFrames={} referenceRecoveries={}",
            p->connection.unstable,state.remoteStream.framesLost,state.remoteStream.referenceRecoveryEvents));
    if(state.remoteStream.state==remoteplay::SessionState::LoginPinRequired){
        if(!p->loginPinRequest&&!state.remoteStream.loginPin.pending)
            p->loginPinRequest=state.remoteStream.loginPin.requestId;
        return 7;
    }
    p->loginPinRequest=0;
    const auto& flow=state.metrics.flow;
    const auto& counts=flow.counters;
    const bool vfg=state.applied.frameGenerationBackend==engine::FrameGenerationBackend::Vfg;
    const bool vfgPresented=vfg&&state.fgActive&&counts.generatedPresented>0;
    const unsigned hud=vfg&&state.applied.multiplier>1?(unsigned(state.hudLockState==1)
        | (unsigned(state.dynamicHudState==1)<<1) | (unsigned(state.hudReticleActive)<<2)
        | (unsigned(state.hudSubtitlesActive)<<3)):0u;
    if(show && GetTickCount64()-p->lastSample>=1000){
        p->lastSample=GetTickCount64();
        if(p->quality.sr && (p->quality.videoSrQuality==engine::kVideoSrFsr ||
           (p->quality.dualSrEnabled && p->quality.dualSrQuality==engine::kVideoSrFsr)))
            log::info("fsr-sr",std::format("requested=true srActive={} provider={}",state.srActive,
                state.srActive && !state.fsrSrProviderVersion.empty()?state.fsrSrProviderVersion:"unconfirmed"));
        log::info("session-sample",std::format("source={} sourceNominalFps={:.2f} receivedFps={:.2f} decodedFps={:.2f} ratesReady={} frames={} generated={} processCpuP95Ms={:.2f} presentCpuP95Ms={:.2f} lateP95Ms={:.2f} video={}x{} videoHwnd={:#x}",
          state.remotePlay?"ps5":"file",state.nominalSourceFps,state.remoteStream.receivedFps,state.remoteStream.decodedFps,state.remoteStream.ratesReady,state.frames,state.generated,state.processCpuP95Ms,state.presentCpuP95Ms,state.lateP95Ms,w,h,reinterpret_cast<uintptr_t>(p->video)));
        if(vfg)log::info("vfg-state",std::format("revision={} multiplier={} vfgPresented={} hudRequested={} hudStatic={} hudDynamic={} reticle={} subtitles={} realPresents={} syntheticPresents={} syntheticExpired={} seedEvals={} realPresentFps={:.2f} syntheticPresentFps={:.2f}",
          state.applied.revision,state.applied.multiplier,vfgPresented,state.applied.hudLock,hud&1,(hud>>1)&1,(hud>>2)&1,(hud>>3)&1,
          counts.realPresented,counts.generatedPresented,counts.generatedExpiredAfterEval,counts.fgWarmup,flow.realPresentFps,flow.generatedPresentFps));
    }
    const int effects = (int(state.applied.multiplier) << 8)
        | (int(state.nrActive) << 12) | (int(state.applying || state.nrPreparing) << 13)
        | (int(!state.backendWarning.empty()) << 14) | (int(state.srActive)<<15)
        | (int(state.applied.antiAlias.enabled && !state.antiAliasPassThrough)<<16) | ((int(state.applied.antiAlias.method)&3)<<17) | ((int(state.applied.antiAlias.method)&4)<<28)
        | (int(state.applied.srTarget)<<19) | (int(state.fgActive)<<22)
        | (int(vfgPresented)<<23) | (int(hud)<<24);
    const bool reflexActive=state.presentationEffective.nvidiaLowLatency==engine::NvidiaLowLatency::On;
    return int(state.transport) | (int(state.presentationEffective.amdAntiLag)<<7)
        | effects | (int(p->connection.unstable)<<28) | (int(receptionUpdated)<<29)
        | static_cast<int>(unsigned(reflexActive)<<31);
}
API bool portal_reception_stats_v1(Player* p,psflow::ReceptionStats* out) noexcept {
    if(!p || !out || !p->connection.reception)return false;
    *out=*p->connection.reception;
    return true;
}
API int portal_tick(Player* p,int sidebar,bool show){return tickPresentation(p,sidebar,show,nullptr);}
API int portal_tick_rect(Player* p,int x,int y,int width,int height,bool show){
    const VideoViewport viewport{x,y,width,height};
    return tickPresentation(p,0,show,&viewport);
}
API bool portal_quality(Player* p,const float* values,size_t count) noexcept {
    static_assert(static_cast<int>(engine::NrRuntime::LmxxfAmd)==4);
    try {
        struct : engine::EnhancementSettings { int nvidiaReflex=0, amdAntiLag=0, finalFpsOnly=0; } q;
        size_t i=0;
#define FIELD(group,label,field,low,high,initial,step) \
        if(i>=count || !std::isfinite(values[i]) || values[i]<low || values[i]>high)return false; \
        q.field=static_cast<decltype(q.field)>(values[i++]);
#include "quality.def"
#undef FIELD
        if(i!=count)return false;
        // Next Boost capture consumes the final presented image. Only one engine interpolates.
        const auto requestedMultiplier=q.multiplier;
        bool externalCapture=static_cast<int>(q.frameGenerationBackend)>=9;
        if(externalCapture){
            q.frameGenerationBackend=engine::EnhancementSettings{}.frameGenerationBackend;
            q.multiplier=1;
        }
        // Only enable the fast estimator at targets with a measured player benefit.
        const auto target=q.srTarget;
        const bool fastMotionTarget=target==pipeline::SrTarget::Uhd4K ||
            target==pipeline::SrTarget::Uhd6K || target==pipeline::SrTarget::Uhd8K;
        if(q.sr && q.videoSrQuality==0 && q.srMotion==engine::MotionSource::Automatic &&
           fastMotionTarget && !q.dualSrEnabled && !q.nr && !q.usesDlaa() && q.multiplier==1)
            q.flow=engine::FlowQuality::Performance;
        if(q.frameGenerationBackend==engine::FrameGenerationBackend::Vfg){
            q.hudLock=q.hudLock&&q.multiplier>1;
            q.dynamicHud=q.subtitleHold=q.hudLock;
            q.hudProtect=q.hudLock?engine::HudProtectMode::Center:engine::HudProtectMode::Off;
        }
        for(auto& layer:q.nrLayers){layer.lowLatencyPairing=q.lowLatency;layer.runtime=q.nrRuntime;}
        const auto& first=q.nrLayers[0];
        q.nrPolicy=first.sizePolicy;q.model=first.model;q.residual=first.residual;q.nrTemporal=first.temporal;
        if(!p->engine.requestSettings(q))return false;
        if(p->reflexRequested!=bool(q.nvidiaReflex) || p->antiLagRequested!=bool(q.amdAntiLag)){
            auto presentation=p->engine.snapshot().presentation;
            presentation.nvidiaLowLatency=q.nvidiaReflex ? engine::NvidiaLowLatency::On : engine::NvidiaLowLatency::Off;
            presentation.amdAntiLag=bool(q.amdAntiLag);
            p->engine.requestPresentation(presentation);
            p->reflexRequested=bool(q.nvidiaReflex);
            p->antiLagRequested=presentation.amdAntiLag;
        }
        p->externalFg=externalCapture && requestedMultiplier>1;
        p->quality=q;return true;
    }catch(...){return false;}
}

API void portal_login(Player* p,const char* pin){
    if(pin&&p->loginPinRequest){
        p->engine.remotePlayLoginPin(p->loginPinRequest,pin);
        p->loginPinRequest=0;
    }
}


// The callback is synchronous and its strings are borrowed for that call only.
using DiscoveryCallback = void (*)(void*,const char*,bool);
API int portal_discover(DiscoveryCallback callback,void* context) noexcept {
    if(!callback)return -1;
    try {
        const auto report=remoteplay::discoverLocalPs5({});
        for(const auto& host:report.hosts)callback(context,host.host.c_str(),host.standby);
        return report.error;
    }catch(...){return -1;}
}
