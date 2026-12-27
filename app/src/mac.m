#import <Cocoa/Cocoa.h>
#import <AVFoundation/AVFoundation.h>
#import <ImageIO/ImageIO.h>
#import <IOKit/pwr_mgt/IOPMLib.h>

static AVAudioPlayer *audio;
static NSStatusItem *tray;
static int choice;
@interface VerseTarget : NSObject
@end
@implementation VerseTarget
-(void)selectItem:(NSMenuItem*)item { choice=(int)item.tag; }
@end
static VerseTarget *target;
void menu_set(const char *items){
    if(!tray){
        tray=[NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
        tray.button.image=[NSImage imageWithSystemSymbolName:@"waveform" accessibilityDescription:@"Verse"];
        target=[VerseTarget new];
    }
    NSMenu *menu=[NSMenu new];
    for(NSString *row in [[NSString stringWithUTF8String:items] componentsSeparatedByString:@"\n"]){
        if(!row.length){[menu addItem:NSMenuItem.separatorItem];continue;}
        NSInteger tag=[[row substringToIndex:2] integerValue];
        NSString *label=[row substringFromIndex:2];
        BOOL checked=[label hasPrefix:@"✓ "];
        if(checked)label=[label substringFromIndex:2];
        NSMenuItem *item=[menu addItemWithTitle:label action:tag ? @selector(selectItem:) : NULL keyEquivalent:@""];
        item.target=target;
        item.tag=tag;
        item.state=checked ? NSControlStateValueOn : NSControlStateValueOff;
    }
    tray.menu=menu;
}
int selection(void){int n=choice;choice=0;return n;}
static NSString *path;
const char *choose(void){
    NSOpenPanel *p=NSOpenPanel.openPanel;
    if([p runModal]!=NSModalResponseOK)return NULL;
    path=p.URL.path;
    return path.fileSystemRepresentation;
}
double open_audio(const char *file){
    AVAudioPlayer *next=[[AVAudioPlayer alloc] initWithContentsOfURL:[NSURL fileURLWithPath:[NSString stringWithUTF8String:file]] error:nil];
    if(![next prepareToPlay] || !isfinite(next.duration) || next.duration<=0)return 0;
    [audio stop];
    audio=next;
    audio.numberOfLoops=-1;
    return audio.duration;
}
void play_audio(bool on){if(on)[audio play];else [audio pause];}
double position(void){return audio.currentTime;}
void seek_audio(double sec){audio.currentTime=sec;}
void awake(bool on){
    static IOPMAssertionID assertion;
    if(on && !assertion)IOPMAssertionCreateWithName(kIOPMAssertionTypePreventUserIdleDisplaySleep,kIOPMAssertionLevelOn,CFSTR("Showing timed lyrics"),&assertion);
    if(!on && assertion){IOPMAssertionRelease(assertion);assertion=0;}
}
const char *preferences(const char *value){
    NSUserDefaults *defaults=NSUserDefaults.standardUserDefaults;
    NSString *key=@"verse.desktop.preferences";
    if(value)[defaults setObject:[NSString stringWithUTF8String:value] forKey:key];
    return [defaults stringForKey:key].UTF8String ?: "{}";
}
typedef struct { unsigned char *pixels; size_t width, height; } CoverBuffer;

static int read_cover(CGImageSourceRef source, CoverBuffer *out){
    if(!source)return -1;
    NSDictionary *options=@{(id)kCGImageSourceCreateThumbnailFromImageAlways:@YES,
                            (id)kCGImageSourceCreateThumbnailWithTransform:@YES,
                            (id)kCGImageSourceThumbnailMaxPixelSize:@(out->width)};
    CGImageRef image=CGImageSourceCreateThumbnailAtIndex(source,0,(__bridge CFDictionaryRef)options);
    CFRelease(source);
    if(!image)return -1;
    unsigned char pixels[1600][4]={0};
    CGColorSpaceRef space=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    size_t w = CGImageGetWidth(image), h = CGImageGetHeight(image);
    CGBitmapInfo format = (CGBitmapInfo)kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big;
    CGContextRef full = w && h && w <= out->width && h <= out->height
        ? CGBitmapContextCreate(out->pixels,w,h,8,w*4,space,format) : NULL;
    if(!full){CGColorSpaceRelease(space);CGImageRelease(image);return -1;}
    CGContextDrawImage(full,CGRectMake(0,0,w,h),image);
    CGContextRelease(full);
    out->width=w;
    out->height=h;
    // Keep the original 40 × 40 accent sample independent of the display size.
    CGContextRef ctx=CGBitmapContextCreate(pixels,40,40,8,160,space,format);
    CGColorSpaceRelease(space);
    if(!ctx){CGImageRelease(image);return -1;}
    CGContextSetInterpolationQuality(ctx,kCGInterpolationHigh);
    CGContextDrawImage(ctx,CGRectMake(0,0,40,40),image);
    CGContextRelease(ctx);
    CGImageRelease(image);
    struct Bin { int n,r,g,b; } bins[4096]={0};
    for(int i=0;i<1600;i++){
        unsigned char *p=pixels[i];
        struct Bin *bin=&bins[((p[0]>>4)<<8) | (p[1]&240) | (p[2]>>4)];
        bin->n++;bin->r+=p[0];bin->g+=p[1];bin->b+=p[2];
    }
    double best=-1;
    struct Bin *chosen=NULL,*common=bins;
    for(struct Bin *bin=bins;bin<bins+4096;bin++){
        if(!bin->n)continue;
        if(bin->n>common->n)common=bin;
        double hi=MAX(bin->r,MAX(bin->g,bin->b)),lo=MIN(bin->r,MIN(bin->g,bin->b));
        double brightness=hi/(255.*bin->n), saturation=hi>0 ? 1.-lo/hi : 0.;
        if(saturation<=0.25 || brightness<=0.30)continue;
        double score=bin->n*(saturation+0.2)*(brightness+0.2);
        if(score>best){best=score;chosen=bin;}
    }
    if(!chosen)chosen=common;
    int n=chosen->n;
    return ((chosen->r+n/2)/n<<16) | ((chosen->g+n/2)/n<<8) | ((chosen->b+n/2)/n);
}
int artwork_bytes(const unsigned char *bytes,size_t len,CoverBuffer *out){
    if(!out || !len || len>8*1024*1024)return -1;
    @autoreleasepool {
        NSData *data=[NSData dataWithBytesNoCopy:(void*)bytes length:len freeWhenDone:NO];
        return read_cover(CGImageSourceCreateWithData((__bridge CFDataRef)data,NULL),out);
    }
}
int artwork(const char *file,CoverBuffer *out){
    NSURL *url=[NSURL fileURLWithPath:[NSString stringWithUTF8String:file]];
    for(AVMetadataItem *item in [AVURLAsset URLAssetWithURL:url options:nil].commonMetadata){
        if([item.commonKey isEqual:AVMetadataCommonKeyArtwork]){
            NSData *data=item.dataValue;
            return artwork_bytes(data.bytes,data.length,out);
        }
    }
    return read_cover(CGImageSourceCreateWithURL((__bridge CFURLRef)url,NULL),out);
}

void overlay_pointer(float *x,float *y){
    NSPoint point=NSEvent.mouseLocation;
    *x=point.x;
    *y=NSScreen.screens.firstObject.frame.size.height-point.y;
}

// Both players expose the same track property codes in their scripting dictionaries.
typedef NSAppleEventDescriptor Event;
static Event *reference(Event *container, OSType kind, OSType form, Event *selector){
    Event *record = [Event recordDescriptor];
    [record setDescriptor:[Event descriptorWithTypeCode:kind] forKeyword:'want'];
    [record setDescriptor:[Event descriptorWithEnumCode:form] forKeyword:'form'];
    [record setDescriptor:selector forKeyword:'seld'];
    [record setDescriptor:container ?: [Event nullDescriptor] forKeyword:'from'];
    return [record coerceToDescriptorType:'obj '];
}
static Event *property(Event *container, OSType key){
    return reference(container,'prop','prop',[Event descriptorWithTypeCode:key]);
}
static Event *request(Event *app, OSType suite, OSType command, Event *object, NSInteger *status){
    Event *ev=[Event appleEventWithEventClass:suite eventID:command targetDescriptor:app returnID:kAutoGenerateReturnID transactionID:kAnyTransactionID];
    if(object)[ev setParamDescriptor:object forKeyword:keyDirectObject];
    NSError *error=nil;
    Event *reply=[ev sendEventWithOptions:NSAppleEventSendWaitForReply timeout:2 error:&error];
    if(status)*status=error ? error.code : [reply paramDescriptorForKeyword:keyErrorNumber].int32Value;
    return [reply paramDescriptorForKeyword:keyDirectObject];
}
static NSString *bundle(int i){return i==0 ? @"com.spotify.client" : @"com.apple.Music";}
static NSURL *player_url(int i){
    NSURL *url=[NSWorkspace.sharedWorkspace URLForApplicationWithBundleIdentifier:bundle(i)];
    if(url)return url;
    NSString *path=i==0 ? @"/Applications/Spotify.app" : @"/System/Applications/Music.app";
    NSBundle *installed=[NSBundle bundleWithPath:path];
    return [installed.bundleIdentifier isEqual:bundle(i)] ? installed.bundleURL : nil;
}
void launch_player(int i){
    NSWorkspace *ws=NSWorkspace.sharedWorkspace;
    NSURL *url=player_url(i);
    if(url)[ws openApplicationAtURL:url configuration:NSWorkspaceOpenConfiguration.configuration completionHandler:nil];
}
int player_artwork(int i, char *url, size_t capacity, CoverBuffer *out){
    @autoreleasepool {
        NSRunningApplication *running=[NSRunningApplication runningApplicationsWithBundleIdentifier:bundle(i)].firstObject;
        if(!running)return -1;
        Event *app=[Event descriptorWithProcessIdentifier:running.processIdentifier];
        Event *track=property(nil,'pTrk');
        if(i==0){
            NSString *link=request(app,'core','getd',property(track,'aUrl'),NULL).stringValue;
            if(![link getCString:url maxLength:capacity encoding:NSUTF8StringEncoding])url[0]=0;
            return -1;
        }
        Event *first=reference(track,'cArt','indx',[Event descriptorWithInt32:1]);
        NSData *data=request(app,'core','getd',property(first,'pRaw'),NULL).data;
        return artwork_bytes(data.bytes,data.length,out);
    }
}
static NSDictionary *read_player(int i, bool toggle, bool connecting){
    NSRunningApplication *running=[NSRunningApplication runningApplicationsWithBundleIdentifier:bundle(i)].firstObject;
    if(!running)return @{@"state":player_url(i) ? @"Closed" : @"Not installed"};
    Event *app=[Event descriptorWithProcessIdentifier:running.processIdentifier];
    if(connecting && app.aeDesc){
        OSStatus access=AEDeterminePermissionToAutomateTarget(app.aeDesc,typeWildCard,typeWildCard,true);
        if(access==errAEEventNotPermitted || access==errAEEventWouldRequireUserConsent)
            return @{@"state":@"Allow Automation"};
        if(access==procNotFound)return @{@"state":@"Closed"};
    }
    NSInteger error=0;
    if(toggle)request(app,i==0?'spfy':'hook','PlPs',nil,&error);
    Event *state=request(app,'core','getd',property(nil,'pPlS'),&error);
    if(error==errAEEventNotPermitted || error==errAEEventWouldRequireUserConsent)return @{@"state":@"Allow Automation"};
    if(error || !state.enumCodeValue)return @{@"state":@"No response"};
    BOOL playing=state.enumCodeValue=='kPSP';
    if(!playing && state.enumCodeValue!='kPSp')return @{@"state":@"Ready"};
    Event *track=property(nil,'pTrk');
    NSString *title=request(app,'core','getd',property(track,'pnam'),NULL).stringValue;
    if(!title.length && i==1)title=request(app,'core','getd',property(nil,'pStT'),NULL).stringValue;
    if(!title.length)return @{@"state":@"No song title"};
    NSString *artist=request(app,'core','getd',property(track,'pArt'),NULL).stringValue;
    double seconds=request(app,'core','getd',property(track,'pDur'),NULL).doubleValue;
    if(!isfinite(seconds) || seconds<0)seconds=0;
    double sent=NSProcessInfo.processInfo.systemUptime;
    Event *position=request(app,'core','getd',property(nil,'pPos'),&error);
    double at=position.doubleValue;
    if(error || !position || !isfinite(at) || at<0)return @{@"state":@"No playback time"};
    // The playhead was sampled near the midpoint of the Apple event round trip.
    if(playing)at+=(NSProcessInfo.processInfo.systemUptime-sent)*0.5;
    return @{@"state":playing?@"Playing":@"Paused", @"title":title, @"artist":artist ?: @"",
             @"duration":@(i==0 ? seconds/1000.0 : seconds), @"at":@(at)};
}
void player_json(int i,bool toggle,bool connecting,char *buf,size_t len){
    @autoreleasepool {
        NSData *data=[NSJSONSerialization dataWithJSONObject:read_player(i,toggle,connecting) options:0 error:nil];
        if(data.length<len && data.length)memcpy(buf,data.bytes,data.length);
    }
}
