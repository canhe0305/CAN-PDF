#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <Vision/Vision.h>
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    char *text;
    double confidence;
    double x0;
    double y0;
    double x1;
    double y1;
} VisionLine;

typedef struct {
    VisionLine *lines;
    size_t count;
    char *error;
} VisionResult;

static char *dup_cstr(NSString *str) {
    if (!str) return NULL;
    const char *utf8 = [str UTF8String];
    if (!utf8) return NULL;
    size_t len = strlen(utf8);
    char *copy = (char *)malloc(len + 1);
    if (copy) memcpy(copy, utf8, len + 1);
    return copy;
}

static void run_vision_on_cgimage(CGImageRef image,
                                  uint32_t width,
                                  uint32_t height,
                                  const char *lang,
                                  VisionResult *out) {
    memset(out, 0, sizeof(*out));
    if (!image || width == 0 || height == 0) {
        out->error = dup_cstr(@"无效的 OCR 图像。");
        return;
    }

    @autoreleasepool {
        VNRecognizeTextRequest *request = [[VNRecognizeTextRequest alloc] init];
        request.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
        request.usesLanguageCorrection = YES;

        NSString *langStr = lang ? [NSString stringWithUTF8String:lang] : @"chi_sim+eng";
        NSString *lower = [[langStr stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]] lowercaseString];
        if ([lower isEqualToString:@"eng"] || [lower isEqualToString:@"en"] || [lower hasPrefix:@"en-"]) {
            request.recognitionLanguages = @[ @"en-US" ];
        } else {
            request.recognitionLanguages = @[ @"zh-Hans", @"en-US" ];
        }

        NSError *err = nil;
        VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithCGImage:image options:@{}];
        BOOL ok = [handler performRequests:@[ request ] error:&err];
        if (!ok) {
            NSString *msg = err ? err.localizedDescription : @"Vision OCR 执行失败";
            out->error = dup_cstr([NSString stringWithFormat:@"Apple Vision OCR 失败：%@", msg]);
            return;
        }

        NSArray<VNRecognizedTextObservation *> *observations = request.results;
        if (!observations || observations.count == 0) {
            return;
        }

        VisionLine *buf = (VisionLine *)calloc(observations.count, sizeof(VisionLine));
        if (!buf) {
            out->error = dup_cstr(@"内存不足，无法分配 OCR 结果。");
            return;
        }

        size_t n = 0;
        for (VNRecognizedTextObservation *obs in observations) {
            VNRecognizedText *top = [[obs topCandidates:1] firstObject];
            if (!top || top.string.length == 0) continue;

            CGRect box = obs.boundingBox;
            double x0 = box.origin.x * (double)width;
            double x1 = (box.origin.x + box.size.width) * (double)width;
            double y0 = (1.0 - (box.origin.y + box.size.height)) * (double)height;
            double y1 = (1.0 - box.origin.y) * (double)height;

            buf[n].text = dup_cstr(top.string);
            buf[n].confidence = (double)top.confidence;
            buf[n].x0 = x0;
            buf[n].y0 = y0;
            buf[n].x1 = x1;
            buf[n].y1 = y1;
            n++;
        }

        out->lines = buf;
        out->count = n;
    }
}

void canpdf_vision_ocr_rgba(const uint8_t *rgba,
                            uint32_t width,
                            uint32_t height,
                            const char *lang,
                            VisionResult *out) {
    memset(out, 0, sizeof(*out));
    if (!rgba || width == 0 || height == 0) {
        out->error = dup_cstr(@"系统 OCR 图像尺寸无效。");
        return;
    }

    size_t byte_count = (size_t)width * (size_t)height * 4;
    CGDataProviderRef provider = CGDataProviderCreateWithData(NULL, rgba, byte_count, NULL);
    if (!provider) {
        out->error = dup_cstr(@"无法创建图像数据提供者。");
        return;
    }

    CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
    CGImageRef image = CGImageCreate(
        width,
        height,
        8,
        32,
        (size_t)width * 4,
        cs,
        kCGBitmapByteOrderDefault | kCGImageAlphaLast,
        provider,
        NULL,
        false,
        kCGRenderingIntentDefault);

    CGColorSpaceRelease(cs);
    CGDataProviderRelease(provider);

    if (!image) {
        out->error = dup_cstr(@"无法构建 CGImage。");
        return;
    }

    run_vision_on_cgimage(image, width, height, lang, out);
    CGImageRelease(image);
}

void canpdf_vision_ocr_pdf_page(const char *pdf_path,
                                uint32_t page_1based,
                                const char *lang,
                                uint32_t *out_w,
                                uint32_t *out_h,
                                VisionResult *out) {
    memset(out, 0, sizeof(*out));
    if (out_w) *out_w = 0;
    if (out_h) *out_h = 0;

    if (!pdf_path) {
        out->error = dup_cstr(@"PDF 路径无效。");
        return;
    }

    @autoreleasepool {
        NSString *pathStr = [NSString stringWithUTF8String:pdf_path];
        NSURL *url = pathStr ? [NSURL fileURLWithPath:pathStr] : nil;
        CGPDFDocumentRef doc = url ? CGPDFDocumentCreateWithURL((__bridge CFURLRef)url) : NULL;
        if (!doc) {
            out->error = dup_cstr(@"无法打开 PDF 文件进行 OCR。");
            return;
        }

        size_t page_count = CGPDFDocumentGetNumberOfPages(doc);
        if (page_1based == 0 || (size_t)page_1based > page_count) {
            CGPDFDocumentRelease(doc);
            out->error = dup_cstr([NSString stringWithFormat:@"页码 %u 超出范围 (1..=%zu)", page_1based, page_count]);
            return;
        }

        CGPDFPageRef page = CGPDFDocumentGetPage(doc, (size_t)page_1based);
        if (!page) {
            CGPDFDocumentRelease(doc);
            out->error = dup_cstr(@"无法读取 PDF 页面。");
            return;
        }

        CGRect crop = CGPDFPageGetBoxRect(page, kCGPDFCropBox);
        int rot = CGPDFPageGetRotationAngle(page);
        double page_w = (rot == 90 || rot == 270) ? crop.size.height : crop.size.width;
        double page_h = (rot == 90 || rot == 270) ? crop.size.width : crop.size.height;
        double raw_w = fmax(page_w * 2.0, 1.0);
        double raw_h = fmax(page_h * 2.0, 1.0);
        double scale = fmin(2400.0 / fmax(raw_w, raw_h), 1.0);
        uint32_t dest_w = (uint32_t)fmax(round(raw_w * scale), 1.0);
        uint32_t dest_h = (uint32_t)fmax(round(raw_h * scale), 1.0);

        CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
        CGContextRef ctx = CGBitmapContextCreate(
            NULL,
            dest_w,
            dest_h,
            8,
            (size_t)dest_w * 4,
            cs,
            kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst);
        CGColorSpaceRelease(cs);

        if (!ctx) {
            CGPDFDocumentRelease(doc);
            out->error = dup_cstr(@"无法创建 PDF 页面渲染画布。");
            return;
        }

        CGContextSetRGBFillColor(ctx, 1.0, 1.0, 1.0, 1.0);
        CGContextFillRect(ctx, CGRectMake(0, 0, dest_w, dest_h));

        CGAffineTransform transform = CGPDFPageGetDrawingTransform(
            page,
            kCGPDFCropBox,
            CGRectMake(0, 0, dest_w, dest_h),
            0,
            true);
        CGContextConcatCTM(ctx, transform);
        CGContextDrawPDFPage(ctx, page);

        CGImageRef image = CGBitmapContextCreateImage(ctx);
        CGContextRelease(ctx);
        CGPDFDocumentRelease(doc);

        if (!image) {
            out->error = dup_cstr(@"无法导出 PDF 页面图像。");
            return;
        }

        if (out_w) *out_w = dest_w;
        if (out_h) *out_h = dest_h;
        run_vision_on_cgimage(image, dest_w, dest_h, lang, out);
        CGImageRelease(image);
    }
}

void canpdf_vision_free(VisionResult *res) {
    if (!res) return;
    if (res->lines) {
        for (size_t i = 0; i < res->count; i++) {
            free(res->lines[i].text);
        }
        free(res->lines);
    }
    free(res->error);
    memset(res, 0, sizeof(*res));
}
