#import <AppKit/AppKit.h>
#import <PDFKit/PDFKit.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

static char *dup_cstr_print(NSString *str) {
    if (!str) return NULL;
    const char *utf8 = [str UTF8String];
    if (!utf8) return NULL;
    size_t len = strlen(utf8);
    char *copy = (char *)malloc(len + 1);
    if (copy) memcpy(copy, utf8, len + 1);
    return copy;
}

bool canpdf_macos_print_pdf(const uint8_t *bytes,
                            size_t len,
                            const char *title,
                            char **out_error) {
    if (out_error) *out_error = NULL;
    if (!bytes || len == 0) {
        if (out_error) *out_error = dup_cstr_print(@"PDF 数据为空，无法打印。");
        return false;
    }

    @autoreleasepool {
        NSData *data = [NSData dataWithBytes:bytes length:len];
        PDFDocument *doc = [[PDFDocument alloc] initWithData:data];
        if (!doc || doc.pageCount == 0) {
            if (out_error) *out_error = dup_cstr_print(@"无法解析 PDF 文档以进行打印。");
            return false;
        }

        NSPrintInfo *printInfo = [[NSPrintInfo sharedPrintInfo] copy];
        [printInfo setHorizontalPagination:NSPrintingPaginationModeFit];
        [printInfo setVerticalPagination:NSPrintingPaginationModeFit];
        [printInfo setHorizontallyCentered:YES];
        [printInfo setVerticallyCentered:YES];

        NSPrintOperation *op = [doc printOperationForPrintInfo:printInfo
                                                   scalingMode:kPDFPrintPageScaleToFit
                                                    autoRotate:YES];
        if (!op) {
            if (out_error) *out_error = dup_cstr_print(@"无法创建系统打印任务。");
            return false;
        }
        if (title && strlen(title) > 0) {
            NSString *jobTitle = [NSString stringWithUTF8String:title];
            if (jobTitle) [op setJobTitle:jobTitle];
        }
        [op setShowsPrintPanel:YES];
        [op setShowsProgressPanel:YES];
        [op runOperation];
        return true;
    }
}

void canpdf_macos_print_free_error(char *err) {
    free(err);
}
