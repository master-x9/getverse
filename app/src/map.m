#import <MapKit/MapKit.h>

// All locations are presets. Neither the lyrics nor the Mac's location are sent.
static MKMapSnapshotOptions *camera(CLLocationCoordinate2D center, NSSize size, double distance, double pitch, double heading) {
    MKMapSnapshotOptions *options = [MKMapSnapshotOptions new];
    options.size = size;
    options.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
    if (@available(macOS 14, *)) {
        MKStandardMapConfiguration *config = [[MKStandardMapConfiguration alloc]
            initWithElevationStyle:pitch ? MKMapElevationStyleRealistic : MKMapElevationStyleFlat];
        config.pointOfInterestFilter = MKPointOfInterestFilter.filterExcludingAllCategories;
        options.preferredConfiguration = config;
    }
    options.camera = [MKMapCamera cameraLookingAtCenterCoordinate:center fromDistance:distance pitch:pitch heading:heading];
    return options;
}

static const unsigned char *rgba(MKMapSnapshot *map, size_t w, size_t h) {
    CGImageRef image = [map.image CGImageForProposedRect:NULL context:nil hints:nil];
    if (!image || !map.image.size.width || !map.image.size.height) return NULL;
    // eframe copies the result immediately on the main thread.
    static NSMutableData *pixels;
    if (!pixels) pixels = [NSMutableData dataWithLength:1800 * 1200 * 4];
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(pixels.mutableBytes, w, h, 8, w * 4,
                                            space, (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
    CGColorSpaceRelease(space);
    if (!ctx) return NULL;
    CGContextDrawImage(ctx, CGRectMake(0, 0, w, h), image);
    CGContextRelease(ctx);
    return pixels.bytes;
}

const unsigned char *verse_place(unsigned i) {
    static const double locations[][4] = {
        {1.2820,103.8625,850,28}, {21.2765,-157.8275,960,32},
        {37.7952,-122.3939,620,25}, {37.8199,-122.4783,2400,27},
        {37.6213,-122.3790,2500,8}, {37.7425,-119.5936,2900,82},
        {40.7580,-73.9855,440,5}
    };
    enum { count = sizeof(locations) / sizeof(*locations) };
    if (i >= count) return NULL;
    static MKMapSnapshot *images[count];
    static MKMapSnapshotter *pending[count];
    static NSTimeInterval retry[count];
    if (images[i]) return rgba(images[i], 800, 320);
    if (!pending[i] && NSDate.timeIntervalSinceReferenceDate >= retry[i]) {
        const double *pt = locations[i];
        MKMapSnapshotOptions *options = camera(CLLocationCoordinate2DMake(pt[0],pt[1]),
            NSMakeSize(400,160),pt[2],52,pt[3]);
        pending[i] = [[MKMapSnapshotter alloc] initWithOptions:options];
        [pending[i] startWithCompletionHandler:^(MKMapSnapshot *result, NSError *error) {
            images[i] = result;
            pending[i] = nil;
            retry[i] = NSDate.timeIntervalSinceReferenceDate + 60;
        }];
    }
    return NULL;
}

static MKMapItem *waypoint(double lat, double lon) {
    if (@available(macOS 26, *)) {
        return [[MKMapItem alloc] initWithLocation:[[CLLocation alloc] initWithLatitude:lat longitude:lon] address:nil];
    } else {
        return [[MKMapItem alloc] initWithPlacemark:[[MKPlacemark alloc] initWithCoordinate:CLLocationCoordinate2DMake(lat, lon)]];
    }
}

// Keep the instructions paired with the same polyline that provided the pixels.
static NSData *guidance;

const unsigned char *verse_guidance(size_t *length) {
    *length = guidance.length;
    return guidance.bytes;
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
        guidance = nil;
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
                MKRoute *walk = result.routes.firstObject;
                if (walk.polyline.pointCount > 1) {
                    route = walk.polyline;
                    NSMutableArray *turns = [NSMutableArray array];
                    double distance = 0;
                    for (MKRouteStep *step in walk.steps) {
                        distance += step.distance;
                        if (step.instructions.length) [turns addObject:@[@(distance),step.instructions]];
                    }
                    guidance = [NSJSONSerialization dataWithJSONObject:turns options:0 error:nil];
                } else retry[0] = NSDate.timeIntervalSinceReferenceDate + 60;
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
            double span = MAX(bounds.size.width, bounds.size.height) * MKMetersPerMapPointAtLatitude(center.latitude);
            MKMapSnapshotOptions *options = camera(center, NSMakeSize(900,600), MAX(1050,2.58 * span),
                                                  tilted ? 47 : 0, tilted ? -10 : 0);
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
    return rgba(map,1800,1200);
}

// Use the same time zone as the host app, including a possible midnight rollover.
int verse_minutes(float after) {
    NSDate *arrival = [NSDate dateWithTimeIntervalSinceNow:after];
    NSDateComponents *parts = [NSCalendar.currentCalendar
        components:NSCalendarUnitHour | NSCalendarUnitMinute fromDate:arrival];
    return (int)(parts.hour * 60 + parts.minute);
}
