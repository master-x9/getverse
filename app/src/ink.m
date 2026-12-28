#import <Cocoa/Cocoa.h>
#import <CoreText/CoreText.h>

static NSFont *face(size_t style, CGFloat em) {
    BOOL regular = style >= 8;
    if (regular) style -= 8;
    NSFontWeight weight = regular ? NSFontWeightRegular : NSFontWeightSemibold;
    NSFont *base = [NSFont systemFontOfSize:em weight:weight];
    if (style == 1 || style == 2) {
        NSFontDescriptorSystemDesign design = style == 1 ? NSFontDescriptorSystemDesignRounded : NSFontDescriptorSystemDesignSerif;
        NSFontDescriptor *descriptor = [base.fontDescriptor fontDescriptorWithDesign:design];
        return descriptor ? [NSFont fontWithDescriptor:descriptor size:em] ?: base : base;
    }
    if (style == 7) return [NSFont monospacedSystemFontOfSize:em weight:regular ? NSFontWeightRegular : NSFontWeightBold];
    if (style < 3 || style > 6) return base;
    NSString *names[][2] = {
        {@"HelveticaNeue-Bold", @"HelveticaNeue"},
        {@"AvenirNext-Bold", @"AvenirNext-Regular"},
        {@"Futura-Bold", @"Futura-Medium"},
        {@"Didot-Bold", @"Didot"}
    };
    return [NSFont fontWithName:names[style-3][regular] size:em] ?: base;
}

typedef struct {
    size_t width, height;
    float em, advance, x, y;
} Metrics;

// Shape the whole run before rasterization so combining marks and fallback
// glyphs stay attached, including during the motion and particle effects.
unsigned char *verse_ink(const unsigned char *bytes, size_t len, size_t style, bool measure, Metrics *out) {
    @autoreleasepool {
        NSString *word = [[NSString alloc] initWithBytes:bytes length:len encoding:NSUTF8StringEncoding];
        if (!word.length) return NULL;
        const BOOL emoji = style == SIZE_MAX - 1;
        const CGFloat em = emoji ? 128 : 192;
        CTLineRef line = NULL;
        NSImage *image = nil;
        CGRect bounds;
        if (style == SIZE_MAX) {
            image = [NSImage imageWithSystemSymbolName:word accessibilityDescription:nil];
            if (!image) return NULL;
            image = [image imageWithSymbolConfiguration:
                       [NSImageSymbolConfiguration configurationWithPointSize:em weight:NSFontWeightBold]];
            bounds = (CGRect){CGPointZero, image.size};
            out->advance = image.size.width / em;
            if (measure) return NULL;
        } else {
            NSFont *font = emoji ? [NSFont fontWithName:@"AppleColorEmoji" size:em] : face(style,em);
            if (!font) return NULL;
            NSAttributedString *text = [[NSAttributedString alloc] initWithString:word
                             attributes:@{NSFontAttributeName:font,
                                          NSForegroundColorAttributeName:NSColor.whiteColor}];
            line = CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)text);
            out->advance = CTLineGetTypographicBounds(line, NULL, NULL, NULL) / em;
            if (measure) {
                CFRelease(line);
                return NULL;
            }
            bounds = CTLineGetBoundsWithOptions(line, kCTLineBoundsUseGlyphPathBounds);
            if (CGRectIsEmpty(bounds) && out->advance > 0) {
                bounds = CGRectMake(0, -em * 0.4, out->advance * em, em * 1.6);
            }
        }
        if (CGRectIsEmpty(bounds) || !isfinite(bounds.size.width + bounds.size.height)) {
            if (line) CFRelease(line);
            return NULL;
        }
        CGFloat scale = fmin(1., fmin(1780./bounds.size.width, 480./bounds.size.height));
        const size_t w = ceil(bounds.size.width*scale) + 16;
        const size_t h = ceil(bounds.size.height*scale) + 16;
        CGColorSpaceRef space = emoji ? CGColorSpaceCreateWithName(kCGColorSpaceSRGB) : CGColorSpaceCreateDeviceRGB();
        CGContextRef ctx = CGBitmapContextCreate(NULL, w, h, 8, 4*w, space,
                                                 kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
        CGColorSpaceRelease(space);
        if (!ctx) {
            if (line) CFRelease(line);
            return NULL;
        }
        CGFloat left = 8 - bounds.origin.x*scale, bottom = 8 - bounds.origin.y*scale;
        CGContextTranslateCTM(ctx, left, bottom);
        CGContextScaleCTM(ctx, scale, scale);
        CGContextSetShouldSmoothFonts(ctx, false);
        if (line) {
            CGContextSetTextPosition(ctx, 0, 0);
            CTLineDraw(line, ctx);
            CFRelease(line);
        } else {
            [NSGraphicsContext saveGraphicsState];
            NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:ctx flipped:NO];
            [image drawInRect:bounds];
            [NSGraphicsContext restoreGraphicsState];
        }
        unsigned char *rgba = CGBitmapContextGetData(ctx);
        size_t x0 = w, x1 = 0, y0 = h, y1 = 0;
        for (size_t y = 0; y < h; y++) {
            for (size_t x = 0; x < w; x++) {
                if (rgba[(y*w+x)*4+3]) {
                    x0 = MIN(x0, x); x1 = MAX(x1, x+1);
                    y0 = MIN(y0, y); y1 = y+1;
                }
            }
        }
        unsigned char *mask = NULL;
        if (x1 > x0 && y1 > y0) {
            out->width = x1 - x0; out->height = y1 - y0;
            out->em = em * scale;
            out->x = ((x1+x0)*0.5-left) / out->em;
            out->y = ((y1+y0)*0.5-h+bottom) / out->em;
            mask = malloc(out->width*out->height*(emoji ? 4 : 1));
            if (mask) for (size_t y = y0; y < y1; y++) {
                if (emoji) {
                    memcpy(mask+(y-y0)*out->width*4, rgba+(y*w+x0)*4, out->width*4);
                    continue;
                }
                for (size_t x = x0; x < x1; x++)
                    mask[(y-y0)*out->width+x-x0] = rgba[(y*w+x)*4+3];
            }
        }
        CGContextRelease(ctx);
        return mask;
    }
}
