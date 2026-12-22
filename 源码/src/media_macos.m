// AVAssetWriter bridge. Each encoder is owned by its Rust export worker.
#import <AVFoundation/AVFoundation.h>
#import <CoreVideo/CoreVideo.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>

@interface PWEncoder : NSObject
@property (strong) AVAssetWriter *writer;
@property (strong) AVAssetWriterInput *input;
@property (strong) AVAssetWriterInputPixelBufferAdaptor *adaptor;
@property uint32_t width, height;
@property CMTime end;
@end
@implementation PWEncoder
@end

int32_t pw_open(void **out, const char *path, uint32_t w, uint32_t h,
                uint32_t fps, uint32_t bitrate) {
    @autoreleasepool {
        NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
        // Rust reserves a unique empty sibling file; AVAssetWriter requires an absent file.
        if (unlink(path) != 0) return -1;
        PWEncoder *e = [PWEncoder new];
        e.width = w;
        e.height = h;
        e.writer = [[AVAssetWriter alloc] initWithURL:url fileType:AVFileTypeMPEG4 error:nil];
        if (!e.writer) return -1;
        NSDictionary *settings = @{
            AVVideoCodecKey: AVVideoCodecTypeH264,
            AVVideoWidthKey: @(w), AVVideoHeightKey: @(h),
            AVVideoCompressionPropertiesKey: @{
                AVVideoAverageBitRateKey: @(bitrate),
                AVVideoExpectedSourceFrameRateKey: @(fps)
            },
            AVVideoColorPropertiesKey: @{
                AVVideoColorPrimariesKey: AVVideoColorPrimaries_SMPTE_C,
                AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
                AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_601_4
            }
        };
        if (![e.writer canApplyOutputSettings:settings forMediaType:AVMediaTypeVideo]) return -1;
        e.input = [AVAssetWriterInput assetWriterInputWithMediaType:AVMediaTypeVideo outputSettings:settings];
        if (![e.writer canAddInput:e.input]) return -1;
        e.adaptor = [AVAssetWriterInputPixelBufferAdaptor assetWriterInputPixelBufferAdaptorWithAssetWriterInput:e.input sourcePixelBufferAttributes:@{
            (id)kCVPixelBufferPixelFormatTypeKey: @(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange),
            (id)kCVPixelBufferWidthKey: @(w), (id)kCVPixelBufferHeightKey: @(h)
        }];
        [e.writer addInput:e.input];
        if (![e.writer startWriting]) return -1;
        [e.writer startSessionAtSourceTime:kCMTimeZero];
        *out = (__bridge_retained void *)e;
        return 0;
    }
}

int32_t pw_write(void *handle, const uint8_t *data, uint32_t len, int64_t time, int64_t duration) {
    @autoreleasepool {
        PWEncoder *e = (__bridge PWEncoder *)handle;
        if (len != e.width * e.height * 3 / 2) return -1;
        // Wait for back-pressure on the worker, while detecting a failed/stalled writer.
        for (unsigned i = 0; !e.input.readyForMoreMediaData; ++i) {
            if (e.writer.status != AVAssetWriterStatusWriting || i == 30000) return -1;
            usleep(1000);
        }
        CVPixelBufferRef buffer = NULL;
        if (!e.adaptor.pixelBufferPool || CVPixelBufferPoolCreatePixelBuffer(NULL, e.adaptor.pixelBufferPool, &buffer) != kCVReturnSuccess) return -1;
        if (CVPixelBufferLockBaseAddress(buffer, 0) != kCVReturnSuccess) {
            CVPixelBufferRelease(buffer);
            return -1;
        }
        for (size_t plane = 0; plane < 2; ++plane) {
            uint8_t *dst = CVPixelBufferGetBaseAddressOfPlane(buffer, plane);
            size_t stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane);
            size_t rows = plane ? e.height / 2 : e.height;
            const uint8_t *src = data + (plane ? e.width * e.height : 0);
            for (size_t y = 0; y < rows; ++y) memcpy(dst + y * stride, src + y * e.width, e.width);
        }
        CVPixelBufferUnlockBaseAddress(buffer, 0);
        BOOL ok = [e.adaptor appendPixelBuffer:buffer withPresentationTime:CMTimeMake(time, 10000000)];
        CVPixelBufferRelease(buffer);
        e.end = CMTimeMake(time + duration, 10000000);
        return ok ? 0 : -1;
    }
}

int32_t pw_close(void *handle, int finish) {
    @autoreleasepool {
        PWEncoder *e = (__bridge_transfer PWEncoder *)handle;
        if (!finish) {
            [e.writer cancelWriting];
            return 0;
        }
        [e.writer endSessionAtSourceTime:e.end];
        [e.input markAsFinished];
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        [e.writer finishWritingWithCompletionHandler:^{ dispatch_semaphore_signal(done); }];
        if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 60 * NSEC_PER_SEC)) != 0) {
            [e.writer cancelWriting];
            return -1;
        }
        return e.writer.status == AVAssetWriterStatusCompleted ? 0 : -1;
    }
}
