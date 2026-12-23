// Printing on the Mac: AppKit's print panel with a PDF that PDFKit draws.
#import <AppKit/AppKit.h>
#import <PDFKit/PDFKit.h>
#include <dlfcn.h>

#include "kit_native.h"

// Half an inch, the margin a print has unless the panel changes it.
static const CGFloat kMargin = 36.0;

// PDFKit is loaded for the first print only, so the app does not link it.
static Class pdf_document_class(void) {
    static Class found = Nil;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        if (dlopen("/System/Library/Frameworks/PDFKit.framework/PDFKit", RTLD_LAZY | RTLD_LOCAL)) found = NSClassFromString(@"PDFDocument");
    });
    return found;
}

static NSPrintInfo *print_info(double width, double height) {
    NSPrintInfo *info = [NSPrintInfo.sharedPrintInfo copy];
    info.paperSize = NSMakeSize(width, height);
    info.orientation = NSPaperOrientationPortrait;
    info.topMargin = info.rightMargin = info.bottomMargin = info.leftMargin = kMargin;
    info.horizontallyCentered = YES;
    info.verticallyCentered = YES;
    info.dictionary[NSPrintCopies] = @1;
    return info;
}

uint32_t ts_kit_print_pdf(const uint8_t *pdf, uint64_t len, const uint8_t *name, uint64_t name_len, double width, double height) {
    if (!NSThread.isMainThread) return TS_PRINT_UNSUPPORTED;
    @autoreleasepool {
        [NSApplication sharedApplication];
        Class documents = pdf_document_class();
        if (!documents) return TS_PRINT_UNSUPPORTED;
        PDFDocument *document = [[documents alloc] initWithData:[NSData dataWithBytes:pdf length:(NSUInteger)len]];
        if (!document) return TS_PRINT_UNREADABLE;
        NSPrintOperation *operation = [document printOperationForPrintInfo:print_info(width, height)
                                                               scalingMode:kPDFPrintPageScaleToFit autoRotate:YES];
        if (!operation) return TS_PRINT_FAILED;
        operation.jobTitle = [[NSString alloc] initWithBytes:name length:(NSUInteger)name_len encoding:NSUTF8StringEncoding];
        operation.showsPrintPanel = YES;
        operation.showsProgressPanel = YES;
        return [operation runOperation] ? TS_PRINT_SUBMITTED : TS_PRINT_CANCELLED;
    }
}
