#import <MapKit/MapKit.h>

// Only fixed San Francisco coordinates are used. MapKit never sees the song.
const unsigned char *verse_map(bool tilted, double *points, size_t count) {
    static MKMapSnapshot *shots[2];
    static MKMapSnapshotter *pending[2];
    static NSTimeInterval retry[2];
    static NSMutableData *pixels;
    const CLLocationCoordinate2D center = CLLocationCoordinate2DMake(37.786, -122.409);
    MKMapSnapshot *map = shots[tilted];
    if (!map) {
        if (!pending[tilted] && NSDate.timeIntervalSinceReferenceDate >= retry[tilted]) {
            MKMapSnapshotOptions *options = [MKMapSnapshotOptions new];
            options.size = NSMakeSize(900, 600);
            options.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
            options.camera = [MKMapCamera cameraLookingAtCenterCoordinate:center
                         fromDistance:3100 pitch:tilted ? 45 : 0 heading:0];
            pending[tilted] = [[MKMapSnapshotter alloc] initWithOptions:options];
            [pending[tilted] startWithCompletionHandler:^(MKMapSnapshot *snapshot, NSError *error) {
                shots[tilted] = snapshot;
                pending[tilted] = nil;
                retry[tilted] = NSDate.timeIntervalSinceReferenceDate + 60;
            }];
        }
        return NULL;
    }
    NSSize size = map.image.size;
    CGImageRef image = [map.image CGImageForProposedRect:NULL context:nil hints:nil];
    if (!image || !size.width || !size.height) return NULL;
    // eframe copies the result immediately on the main thread.
    if (!pixels) pixels = [NSMutableData dataWithLength:1800 * 1200 * 4];
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(pixels.mutableBytes, 1800, 1200, 8, 1800 * 4,
                                            space, (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
    CGColorSpaceRelease(space);
    if (!ctx) return NULL;
    CGContextDrawImage(ctx, CGRectMake(0, 0, 1800, 1200), image);
    CGContextRelease(ctx);
    NSPoint north = [map pointForCoordinate:CLLocationCoordinate2DMake(center.latitude + 0.001, center.longitude)];
    BOOL flipped = north.y < [map pointForCoordinate:center].y;
    for (size_t i = 0; i < count; i++) {
        double *pt = points + i * 2;
        NSPoint projected = [map pointForCoordinate:CLLocationCoordinate2DMake(pt[0], pt[1])];
        pt[0] = projected.x / size.width;
        pt[1] = flipped ? projected.y / size.height : 1 - projected.y / size.height;
    }
    return pixels.bytes;
}

// Use the same time zone as the host app, including a possible midnight rollover.
int verse_minutes(float after) {
    NSDate *arrival = [NSDate dateWithTimeIntervalSinceNow:after];
    NSDateComponents *parts = [NSCalendar.currentCalendar
        components:NSCalendarUnitHour | NSCalendarUnitMinute fromDate:arrival];
    return (int)(parts.hour * 60 + parts.minute);
}
