#include <jxl/encode.h>
#include <jxl/decode.h>
#include <jxl/thread_parallel_runner.h>
#include <cstdlib>
#include <cstring>
#include <vector>
#include <memory>

// Rust admission leases bound the sum of these per-job runner thread counts.
namespace {
constexpr size_t limit = 512ULL * 1024 * 1024;
struct Encoder { JxlEncoder* p=JxlEncoderCreate(nullptr); ~Encoder(){JxlEncoderDestroy(p);} };
struct Decoder { JxlDecoder* p=JxlDecoderCreate(nullptr); ~Decoder(){JxlDecoderDestroy(p);} };
struct Runner {void* p;explicit Runner(size_t n):p(JxlThreadParallelRunnerCreate(nullptr,n)){}~Runner(){if(p)JxlThreadParallelRunnerDestroy(p);}};
int copy_out(const std::vector<unsigned char>& v, unsigned char** out, size_t* size) {
    *out=static_cast<unsigned char*>(std::malloc(v.size()));
    if(!*out) return 1;
    std::memcpy(*out,v.data(),v.size()); *size=v.size(); return 0;
}
}
extern "C" {
void convertine_jxl_free(void* p) { std::free(p); }
int convertine_jxl_encode(const unsigned char* input, size_t size, unsigned w, unsigned h,
                         unsigned bits, int mode, float distance, int effort,
                         unsigned char** out, size_t* outsize,size_t threads,unsigned channels,const unsigned char* icc,size_t icc_size,const unsigned char* exif,size_t exif_size) {
 try {
    Runner runner(threads);if(!runner.p)return 1;
    Encoder e; if(!e.p) return 1;
    if(JxlEncoderSetParallelRunner(e.p,JxlThreadParallelRunner,runner.p)!=JXL_ENC_SUCCESS)return 1;
    auto* f=JxlEncoderFrameSettingsCreate(e.p,nullptr); if(!f) return 1;
    if(JxlEncoderFrameSettingsSetOption(f,JXL_ENC_FRAME_SETTING_EFFORT,effort)!=JXL_ENC_SUCCESS) return 1;
    if(mode==0) {
        if(JxlEncoderUseContainer(e.p,JXL_TRUE)!=JXL_ENC_SUCCESS ||
           JxlEncoderStoreJPEGMetadata(e.p,JXL_TRUE)!=JXL_ENC_SUCCESS) return 1;
        if(JxlEncoderAddJPEGFrame(f,input,size)!=JXL_ENC_SUCCESS) return 3;
    } else {
        if(exif_size) {if(JxlEncoderUseContainer(e.p,JXL_TRUE)!=JXL_ENC_SUCCESS || JxlEncoderUseBoxes(e.p)!=JXL_ENC_SUCCESS)return 1;}
        JxlBasicInfo info; JxlEncoderInitBasicInfo(&info);
        info.xsize=w; info.ysize=h; info.bits_per_sample=bits;
        if(channels<1 || channels>4)return 1;
        info.num_color_channels=channels<3?1:3;info.num_extra_channels=(channels==2 || channels==4)?1:0;info.alpha_bits=info.num_extra_channels?bits:0;
        info.uses_original_profile= mode==1 ? JXL_TRUE : JXL_FALSE;
        JxlColorEncoding color; JxlColorEncodingSetToSRGB(&color,channels<3?JXL_TRUE:JXL_FALSE);
        if(JxlEncoderSetBasicInfo(e.p,&info)!=JXL_ENC_SUCCESS ||
           (icc_size?JxlEncoderSetICCProfile(e.p,icc,icc_size):JxlEncoderSetColorEncoding(e.p,&color))!=JXL_ENC_SUCCESS ||
           JxlEncoderSetFrameDistance(f,mode==1 ? 0.0f:distance)!=JXL_ENC_SUCCESS ||
           JxlEncoderSetFrameLossless(f,mode==1 ? JXL_TRUE:JXL_FALSE)!=JXL_ENC_SUCCESS) return 1;
        JxlPixelFormat pf={channels,bits==16 ? JXL_TYPE_UINT16:JXL_TYPE_UINT8,JXL_NATIVE_ENDIAN,0};
        if(exif_size) {std::vector<unsigned char> box(4,0);box.insert(box.end(),exif,exif+exif_size);const JxlBoxType type={'E','x','i','f'};if(JxlEncoderAddBox(e.p,type,box.data(),box.size(),JXL_FALSE)!=JXL_ENC_SUCCESS)return 1;}
        if(JxlEncoderAddImageFrame(f,&pf,input,size)!=JXL_ENC_SUCCESS) return 1;
    }
    JxlEncoderCloseInput(e.p);
    std::vector<unsigned char> v(65536); size_t used=0;
    for(;;) {
        auto* next=v.data()+used; size_t avail=v.size()-used;
        auto s=JxlEncoderProcessOutput(e.p,&next,&avail); used=v.size()-avail;
        if(s==JXL_ENC_SUCCESS) {v.resize(used); return copy_out(v,out,outsize);}
        if(s!=JXL_ENC_NEED_MORE_OUTPUT || v.size()>=limit) return 1;
        v.resize(v.size()*2);
    }
 } catch(...) {return 1;}
}
int convertine_jxl_icc(const unsigned char* input,size_t size,unsigned char** out,size_t* outsize) {
 try {Decoder d;if(!d.p)return 1;if(JxlDecoderSubscribeEvents(d.p,JXL_DEC_COLOR_ENCODING)!=JXL_DEC_SUCCESS || JxlDecoderSetInput(d.p,input,size)!=JXL_DEC_SUCCESS)return 1;JxlDecoderCloseInput(d.p);for(;;){auto status=JxlDecoderProcessInput(d.p);if(status==JXL_DEC_COLOR_ENCODING){size_t n=0;if(JxlDecoderGetICCProfileSize(d.p,JXL_COLOR_PROFILE_TARGET_DATA,&n)!=JXL_DEC_SUCCESS||n>4*1024*1024)return 1;std::vector<unsigned char> v(n);if(JxlDecoderGetColorAsICCProfile(d.p,JXL_COLOR_PROFILE_TARGET_DATA,v.data(),n)!=JXL_DEC_SUCCESS)return 1;return copy_out(v,out,outsize);}if(status==JXL_DEC_ERROR||status==JXL_DEC_NEED_MORE_INPUT||status==JXL_DEC_SUCCESS)return 1;}}
 catch(...){return 1;}
}
int convertine_jxl_decode(const unsigned char* input,size_t size, int reconstruct, int probe,
                         unsigned* w,unsigned* h,unsigned* bits,
                         unsigned char** out,size_t* outsize,uint64_t budget,size_t threads,unsigned* channels) {
 try {
    Runner runner(probe?0:threads);if(!runner.p)return 1;
    Decoder d; if(!d.p) return 1;
    if(!probe && JxlDecoderSetParallelRunner(d.p,JxlThreadParallelRunner,runner.p)!=JXL_DEC_SUCCESS)return 1;
    if(JxlDecoderSubscribeEvents(d.p,JXL_DEC_BASIC_INFO|JXL_DEC_FULL_IMAGE|JXL_DEC_JPEG_RECONSTRUCTION)!=JXL_DEC_SUCCESS ||
       JxlDecoderSetInput(d.p,input,size)!=JXL_DEC_SUCCESS) return 1;
    JxlDecoderCloseInput(d.p);
    std::vector<unsigned char> v; bool jpeg=false,full=false; size_t used=0;
    std::unique_ptr<unsigned char,decltype(&std::free)> pixels(nullptr,&std::free);size_t pixel_size=0;
    JxlPixelFormat pf={4,JXL_TYPE_UINT8,JXL_NATIVE_ENDIAN,0};
    for(;;) {
        auto s=JxlDecoderProcessInput(d.p);
        if(s==JXL_DEC_BASIC_INFO) {
            JxlBasicInfo info; if(JxlDecoderGetBasicInfo(d.p,&info)!=JXL_DEC_SUCCESS) return 1;
            *w=info.xsize; *h=info.ysize; *bits=info.bits_per_sample>8 ? 16:8;
            *channels=info.num_color_channels+(info.alpha_bits?1:0);
            if(info.have_animation || info.exponent_bits_per_sample || info.bits_per_sample>16 || !*w || !*h ||
               static_cast<uint64_t>(*w)>budget / *h / 4 / (*bits/8)) return 1;
            if(probe) return 0;
            pf.data_type=*bits==16 ? JXL_TYPE_UINT16:JXL_TYPE_UINT8;
            pf.num_channels=*channels;
        } else if(s==JXL_DEC_JPEG_RECONSTRUCTION && reconstruct) {
            jpeg=true; v.resize(65536);
            if(JxlDecoderSetJPEGBuffer(d.p,v.data(),v.size())!=JXL_DEC_SUCCESS) return 1;
        } else if(s==JXL_DEC_JPEG_NEED_MORE_OUTPUT && reconstruct && jpeg) {
            used=v.size()-JxlDecoderReleaseJPEGBuffer(d.p);
            if(v.size()>=limit) return 1;
            v.resize(v.size()*2);
            if(JxlDecoderSetJPEGBuffer(d.p,v.data()+used,v.size()-used)!=JXL_DEC_SUCCESS) return 1;
        } else if(s==JXL_DEC_NEED_IMAGE_OUT_BUFFER) {
            if(reconstruct && !jpeg) return 2;
            size_t n=0;
            if(JxlDecoderImageOutBufferSize(d.p,&pf,&n)!=JXL_DEC_SUCCESS || n>budget) return 1;
            if(!reconstruct) {
                pixels.reset(static_cast<unsigned char*>(std::malloc(n)));if(!pixels)return 1;pixel_size=n;
                if(JxlDecoderSetImageOutBuffer(d.p,&pf,pixels.get(),n)!=JXL_DEC_SUCCESS) return 1;
            } else return 1;
        } else if(s==JXL_DEC_FULL_IMAGE) {full=true;}
        else if(s==JXL_DEC_SUCCESS) {
            if(reconstruct) {
                if(!jpeg) return 2;
                size_t unused=JxlDecoderReleaseJPEGBuffer(d.p);
                v.resize(v.size()-unused);
            } else {if(!full || !pixels)return 1;*out=pixels.release();*outsize=pixel_size;return 0;}
            return copy_out(v,out,outsize);
        } else if(s==JXL_DEC_ERROR || s==JXL_DEC_NEED_MORE_INPUT) return 1;
    }
 } catch(...) {return 1;}
}
}
