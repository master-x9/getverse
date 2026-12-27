#import <MapKit/MapKit.h>

// Only preset San Francisco walks leave the app. No lyrics or user location.
static MKMapItem *waypoint(double lat, double lon) {
    if (@available(macOS 26, *)) {
        return [[MKMapItem alloc] initWithLocation:[[CLLocation alloc] initWithLatitude:lat longitude:lon] address:nil];
    } else {
        return [[MKMapItem alloc] initWithPlacemark:[[MKPlacemark alloc] initWithCoordinate:CLLocationCoordinate2DMake(lat, lon)]];
    }
}

const unsigned char *verse_map(bool tilted, unsigned course, double *points, size_t *count) {
    static const double walks[][3] = {
        {37.7936,-122.3965,225}, {37.7880,-122.4075,270}, {37.7650,-122.4197,180},
        {37.7699,-122.4469,270}, {37.7626,-122.4352,90}, {37.7763,-122.4328,0},
        {37.8009,-122.4244,180}, {37.7807,-122.4721,90}, {37.7989,-122.4099,200},
        {37.7786,-122.3893,250}
    };
    if (course >= sizeof(walks)/sizeof(*walks) || *count < 2) return NULL;
    static MKMapSnapshot *shots[2];
    static MKMapSnapshotter *pending[2];
    static NSTimeInterval retry[2];
    static NSMutableData *pixels;
    static MKDirections *request;
    static MKPolyline *route;
    static unsigned current = UINT_MAX;
    static unsigned revision;
    if (current != course) {
        current = course;
        ++revision;
        [request cancel];
        request = nil;
        route = nil;
        for (int i = 0; i < 2; ++i) {
            [pending[i] cancel];
            pending[i] = nil;
            shots[i] = nil;
            retry[i] = 0;
        }
    }
    unsigned generation = revision;
    if (!route) {
        if (!request && NSDate.timeIntervalSinceReferenceDate >= retry[0]) {
            double lat = walks[course][0], lon = walks[course][1], angle = walks[course][2] * M_PI / 180;
            MKDirectionsRequest *r = [MKDirectionsRequest new];
            r.transportType = MKDirectionsTransportTypeWalking;
            r.source = waypoint(lat,lon);
            r.destination = waypoint(lat + 0.006 * cos(angle), lon + 0.0076 * sin(angle));
            request = [[MKDirections alloc] initWithRequest:r];
            [request calculateDirectionsWithCompletionHandler:^(MKDirectionsResponse *result, NSError *error) {
                if (generation != revision) return;
                MKPolyline *path = result.routes.firstObject.polyline;
                if (path.pointCount > 1) route = path;
                else retry[0] = NSDate.timeIntervalSinceReferenceDate + 60;
                request = nil;
            }];
        }
        return NULL;
    }
    MKMapRect bounds = route.boundingMapRect;
    CLLocationCoordinate2D center = MKCoordinateForMapPoint(MKMapPointMake(MKMapRectGetMidX(bounds), MKMapRectGetMidY(bounds)));
    MKMapSnapshot *map = shots[tilted];
    if (!map) {
        if (!pending[tilted] && NSDate.timeIntervalSinceReferenceDate >= retry[tilted]) {
            MKMapSnapshotOptions *options = [MKMapSnapshotOptions new];
            options.size = NSMakeSize(900, 600);
            options.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
            options.camera = [MKMapCamera cameraLookingAtCenterCoordinate:center
                         fromDistance:MAX(1750, 3.3 * MAX(bounds.size.width, bounds.size.height) * MKMetersPerMapPointAtLatitude(center.latitude))
                         pitch:tilted ? 45 : 0 heading:0];
            pending[tilted] = [[MKMapSnapshotter alloc] initWithOptions:options];
            [pending[tilted] startWithCompletionHandler:^(MKMapSnapshot *snapshot, NSError *error) {
                if (generation != revision) return;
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
    *count = MIN(*count, route.pointCount);
    double metres = 0;
    MKMapPoint previous = route.points[0];
    for (size_t i = 0; i < *count; i++) {
        MKMapPoint point = route.points[i * (route.pointCount - 1) / (*count - 1)];
        metres += MKMetersBetweenMapPoints(previous, point);
        previous = point;
        NSPoint pos = [map pointForCoordinate:MKCoordinateForMapPoint(point)];
        points[i * 3] = pos.x / size.width;
        points[i * 3 + 1] = flipped ? pos.y / size.height : 1 - pos.y / size.height;
        points[i * 3 + 2] = metres;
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
