// Small C ABI around the Windows SDK. Load the optional media components only
// on the export thread, so an edition without Media Foundation can still start.
#define COBJMACROS
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stdlib.h>
#include <string.h>
#include <mfapi.h>
#include <mfidl.h>
#include <mfreadwrite.h>

typedef struct {
    HMODULE platform, readwrite;
    HRESULT (WINAPI *shutdown)(void);
    HRESULT (WINAPI *sample)(IMFSample **);
    HRESULT (WINAPI *buffer)(DWORD, IMFMediaBuffer **);
    IMFSinkWriter *writer;
    DWORD stream;
    BOOL started;
} Encoder;

#define CHECK(call) do { hr = (call); if (FAILED(hr)) goto done; } while (0)
#define RESOLVE(module, ptr, name) do { \
    FARPROC address = GetProcAddress(module, #name); \
    if (!address) { hr = HRESULT_FROM_WIN32(ERROR_PROC_NOT_FOUND); goto done; } \
    memcpy(&(ptr), &address, sizeof(ptr)); \
} while (0)

static HRESULT video_type(IMFMediaType *type, UINT32 width, UINT32 height, UINT32 fps,
                          const GUID *subtype) {
    HRESULT hr;
    CHECK(IMFMediaType_SetGUID(type, &MF_MT_MAJOR_TYPE, &MFMediaType_Video));
    CHECK(IMFMediaType_SetGUID(type, &MF_MT_SUBTYPE, subtype));
    CHECK(IMFMediaType_SetUINT64(type, &MF_MT_FRAME_SIZE, ((UINT64)width << 32) | height));
    CHECK(IMFMediaType_SetUINT64(type, &MF_MT_FRAME_RATE, ((UINT64)fps << 32) | 1));
    CHECK(IMFMediaType_SetUINT64(type, &MF_MT_PIXEL_ASPECT_RATIO, ((UINT64)1 << 32) | 1));
    CHECK(IMFMediaType_SetUINT32(type, &MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive));
done:
    return hr;
}

// All handles, including the COM apartment, belong to one worker.
HRESULT pw_close(Encoder *e, int finish) {
    HRESULT hr = S_OK;
    if (e->writer) {
        if (finish) hr = IMFSinkWriter_Finalize(e->writer);
        IMFSinkWriter_Release(e->writer);
    }
    if (e->started) e->shutdown();
    if (e->readwrite) FreeLibrary(e->readwrite);
    if (e->platform) FreeLibrary(e->platform);
    CoUninitialize();
    free(e);
    return hr;
}

HRESULT pw_open(Encoder **out, const WCHAR *path, UINT32 w, UINT32 h, UINT32 fps, UINT32 bitrate) {
    HRESULT (WINAPI *startup)(ULONG, DWORD);
    HRESULT (WINAPI *make_type)(IMFMediaType **);
    HRESULT (WINAPI *make_writer)(LPCWSTR, IMFByteStream *, IMFAttributes *, IMFSinkWriter **);
    IMFMediaType *input = NULL, *output = NULL;
    Encoder *e = calloc(1, sizeof *e);
    if (!e) return E_OUTOFMEMORY;
    HRESULT hr = CoInitializeEx(NULL, COINIT_MULTITHREADED);
    if (FAILED(hr)) { free(e); return hr; }
    e->platform = LoadLibraryExW(L"mfplat.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
    e->readwrite = LoadLibraryExW(L"mfreadwrite.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!e->platform || !e->readwrite) { hr = HRESULT_FROM_WIN32(ERROR_MOD_NOT_FOUND); goto done; }
    RESOLVE(e->platform, startup, MFStartup);
    RESOLVE(e->platform, e->shutdown, MFShutdown);
    RESOLVE(e->platform, e->sample, MFCreateSample);
    RESOLVE(e->platform, e->buffer, MFCreateMemoryBuffer);
    RESOLVE(e->platform, make_type, MFCreateMediaType);
    RESOLVE(e->readwrite, make_writer, MFCreateSinkWriterFromURL);
    CHECK(startup(MF_VERSION, MFSTARTUP_FULL));
    e->started = TRUE;
    CHECK(make_writer(path, NULL, NULL, &e->writer));
    CHECK(make_type(&output));
    CHECK(video_type(output, w, h, fps, &MFVideoFormat_H264));
    CHECK(IMFMediaType_SetUINT32(output, &MF_MT_AVG_BITRATE, bitrate));
    CHECK(IMFMediaType_SetUINT32(output, &MF_MT_MPEG2_PROFILE, 100)); // H.264 High
    CHECK(IMFSinkWriter_AddStream(e->writer, output, &e->stream));
    CHECK(make_type(&input));
    CHECK(video_type(input, w, h, fps, &MFVideoFormat_NV12));
    CHECK(IMFMediaType_SetUINT32(input, &MF_MT_DEFAULT_STRIDE, w));
    CHECK(IMFSinkWriter_SetInputMediaType(e->writer, e->stream, input, NULL));
    CHECK(IMFSinkWriter_BeginWriting(e->writer));
done:
    if (input) IMFMediaType_Release(input);
    if (output) IMFMediaType_Release(output);
    if (FAILED(hr)) pw_close(e, 0);
    else *out = e;
    return hr;
}

HRESULT pw_write(Encoder *e, const BYTE *frame, DWORD bytes, LONGLONG time, LONGLONG duration) {
    IMFMediaBuffer *buffer = NULL;
    IMFSample *sample = NULL;
    BYTE *data = NULL;
    HRESULT hr;
    CHECK(e->buffer(bytes, &buffer));
    CHECK(IMFMediaBuffer_Lock(buffer, &data, NULL, NULL));
    memcpy(data, frame, bytes);
    CHECK(IMFMediaBuffer_Unlock(buffer));
    CHECK(IMFMediaBuffer_SetCurrentLength(buffer, bytes));
    CHECK(e->sample(&sample));
    CHECK(IMFSample_AddBuffer(sample, buffer));
    CHECK(IMFSample_SetSampleTime(sample, time));
    CHECK(IMFSample_SetSampleDuration(sample, duration));
    CHECK(IMFSinkWriter_WriteSample(e->writer, e->stream, sample));
done:
    if (sample) IMFSample_Release(sample);
    if (buffer) IMFMediaBuffer_Release(buffer);
    return hr;
}
