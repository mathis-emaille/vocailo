// Pont natif macOS (Objective-C / ARC) pour Vocailo.
//
// Regroupe les appels aux frameworks Apple (Core Audio Process Taps 14.2+, AppKit,
// CoreGraphics, Accessibility, Metal) derrière une ABI C simple appelée depuis Rust.

#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <AudioToolbox/AudioToolbox.h>
#import <CoreAudio/AudioHardwareTapping.h>
#import <CoreAudio/CATapDescription.h>
#import <CoreAudio/CoreAudio.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#import <libproc.h>
#import <math.h>
#import <stdlib.h>
#import <string.h>
#import <unistd.h>

static const double VOCAILO_SAMPLE_RATE = 48000.0;

// ------------------------------------------------------------------ utilitaires

static void write_cstr(char *buf, size_t cap, NSString *s) {
    if (!buf || cap == 0) return;
    if (!s) {
        buf[0] = '\0';
        return;
    }
    const char *u = [s UTF8String];
    if (!u) {
        buf[0] = '\0';
        return;
    }
    strlcpy(buf, u, cap);
}

void vocailo_mac_free(void *ptr) {
    free(ptr);
}

static pid_t parent_pid_of(pid_t pid) {
    struct proc_bsdinfo info;
    if (proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &info, (int)sizeof(info)) == (int)sizeof(info)) {
        return (pid_t)info.pbi_ppid;
    }
    return 0;
}

static BOOL is_descendant_of(pid_t pid, pid_t ancestor) {
    pid_t cur = pid;
    for (int i = 0; i < 64 && cur > 1; i++) {
        if (cur == ancestor) return YES;
        pid_t next = parent_pid_of(cur);
        if (next <= 0 || next == cur) break;
        cur = next;
    }
    return NO;
}

static NSString *process_exec_name(pid_t pid) {
    char path[PROC_PIDPATHINFO_MAXSIZE];
    if (proc_pidpath(pid, path, sizeof(path)) > 0) {
        NSString *p = [NSString stringWithUTF8String:path];
        if (p.length > 0) return [p lastPathComponent];
    }
    return nil;
}

/// Remonte la hiérarchie de processus (ex. Discord Helper -> Discord.app) pour trouver
/// l'application propriétaire, son identifiant stable (bundle ID en minuscules) et son nom.
static void resolve_app_owner(pid_t pid, NSString *rawBundleID,
                              NSString **outKey, NSString **outName, NSString **outAppPath) {
    NSRunningApplication *best = nil;
    pid_t cur = pid;
    for (int i = 0; i < 16 && cur > 1; i++) {
        NSRunningApplication *app = [NSRunningApplication runningApplicationWithProcessIdentifier:cur];
        if (app) {
            NSString *path = app.bundleURL.path ?: @"";
            BOOL isHelper = [path containsString:@"/Contents/Frameworks/"]
                         || [path containsString:@"/Contents/Library/"]
                         || [path containsString:@"/Contents/Helpers/"];
            if (app.activationPolicy == NSApplicationActivationPolicyRegular && !isHelper) {
                best = app;
                break;
            }
            if (!best && !isHelper && app.bundleIdentifier.length > 0) {
                best = app;
            }
        }
        pid_t next = parent_pid_of(cur);
        if (next <= 0 || next == cur) break;
        cur = next;
    }

    NSString *key = nil;
    NSString *name = nil;
    NSString *appPath = nil;

    if (best) {
        if (best.bundleIdentifier.length > 0) {
            key = best.bundleIdentifier.lowercaseString;
        }
        if (best.localizedName.length > 0) {
            name = best.localizedName;
        }
        if (best.bundleURL.path.length > 0) {
            appPath = best.bundleURL.path;
        }
    }

    if (key.length == 0 && rawBundleID.length > 0) {
        key = rawBundleID.lowercaseString;
    }
    if (key.length == 0) {
        NSString *exec = process_exec_name(pid);
        if (exec.length > 0) {
            key = exec.lowercaseString;
            if (name.length == 0) name = exec;
        }
    }
    if (name.length == 0) {
        name = process_exec_name(pid) ?: key;
    }

    if (outKey) *outKey = key;
    if (outName) *outName = name;
    if (outAppPath) *outAppPath = appPath;
}

static NSString *copy_cfstring_prop(AudioObjectID obj, AudioObjectPropertySelector sel, AudioObjectPropertyScope scope) {
    AudioObjectPropertyAddress addr = { sel, scope, kAudioObjectPropertyElementMain };
    CFStringRef cf = NULL;
    UInt32 size = sizeof(cf);
    if (AudioObjectGetPropertyData(obj, &addr, 0, NULL, &size, &cf) == noErr && cf) {
        return (__bridge_transfer NSString *)cf;
    }
    return nil;
}

static UInt32 get_u32_prop(AudioObjectID obj, AudioObjectPropertySelector sel, AudioObjectPropertyScope scope, UInt32 fallback) {
    AudioObjectPropertyAddress addr = { sel, scope, kAudioObjectPropertyElementMain };
    UInt32 val = fallback;
    UInt32 size = sizeof(val);
    if (AudioObjectGetPropertyData(obj, &addr, 0, NULL, &size, &val) == noErr) {
        return val;
    }
    return fallback;
}

// ------------------------------------------------------------------ énumération audio

typedef void (*VocailoInputDeviceCb)(void *ud, const char *uid, const char *name, bool is_default);

int32_t vocailo_mac_list_input_devices(VocailoInputDeviceCb cb, void *ud) {
    @autoreleasepool {
        AudioObjectPropertyAddress defAddr = {
            kAudioHardwarePropertyDefaultInputDevice,
            kAudioObjectPropertyScopeGlobal,
            kAudioObjectPropertyElementMain
        };
        AudioDeviceID defaultDev = kAudioObjectUnknown;
        UInt32 defSize = sizeof(defaultDev);
        AudioObjectGetPropertyData(kAudioObjectSystemObject, &defAddr, 0, NULL, &defSize, &defaultDev);

        AudioObjectPropertyAddress listAddr = {
            kAudioHardwarePropertyDevices,
            kAudioObjectPropertyScopeGlobal,
            kAudioObjectPropertyElementMain
        };
        UInt32 dataSize = 0;
        if (AudioObjectGetPropertyDataSize(kAudioObjectSystemObject, &listAddr, 0, NULL, &dataSize) != noErr) {
            return -1;
        }
        UInt32 count = dataSize / sizeof(AudioDeviceID);
        if (count == 0) return 0;
        AudioDeviceID *devs = (AudioDeviceID *)malloc(dataSize);
        if (!devs) return -1;
        if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &listAddr, 0, NULL, &dataSize, devs) != noErr) {
            free(devs);
            return -1;
        }

        for (UInt32 i = 0; i < count; i++) {
            AudioDeviceID dev = devs[i];
            AudioObjectPropertyAddress cfgAddr = {
                kAudioDevicePropertyStreamConfiguration,
                kAudioDevicePropertyScopeInput,
                kAudioObjectPropertyElementMain
            };
            UInt32 cfgSize = 0;
            if (AudioObjectGetPropertyDataSize(dev, &cfgAddr, 0, NULL, &cfgSize) != noErr || cfgSize == 0) {
                continue;
            }
            AudioBufferList *abl = (AudioBufferList *)malloc(cfgSize);
            if (!abl) continue;
            UInt32 channels = 0;
            if (AudioObjectGetPropertyData(dev, &cfgAddr, 0, NULL, &cfgSize, abl) == noErr) {
                for (UInt32 b = 0; b < abl->mNumberBuffers; b++) {
                    channels += abl->mBuffers[b].mNumberChannels;
                }
            }
            free(abl);
            if (channels == 0) continue;

            NSString *uid = copy_cfstring_prop(dev, kAudioDevicePropertyDeviceUID, kAudioObjectPropertyScopeGlobal);
            NSString *name = copy_cfstring_prop(dev, kAudioObjectPropertyName, kAudioObjectPropertyScopeGlobal);
            if (uid.length == 0) continue;
            if (name.length == 0) name = uid;
            cb(ud, uid.UTF8String, name.UTF8String, dev == defaultDev);
        }

        free(devs);
        return 0;
    }
}

typedef void (*VocailoAudioAppCb)(void *ud, const char *exe, const char *name, bool active);

static NSArray<NSNumber *> *all_process_objects(void) {
    AudioObjectPropertyAddress addr = {
        kAudioHardwarePropertyProcessObjectList,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    UInt32 size = 0;
    if (AudioObjectGetPropertyDataSize(kAudioObjectSystemObject, &addr, 0, NULL, &size) != noErr || size == 0) {
        return @[];
    }
    UInt32 count = size / sizeof(AudioObjectID);
    AudioObjectID *objs = (AudioObjectID *)malloc(size);
    if (!objs) return @[];
    NSMutableArray<NSNumber *> *arr = [NSMutableArray arrayWithCapacity:count];
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &addr, 0, NULL, &size, objs) == noErr) {
        for (UInt32 i = 0; i < count; i++) {
            [arr addObject:@(objs[i])];
        }
    }
    free(objs);
    return arr;
}

int32_t vocailo_mac_list_audio_apps(VocailoAudioAppCb cb, void *ud) {
    @autoreleasepool {
        pid_t own = getpid();
        NSArray<NSNumber *> *objs = all_process_objects();
        for (NSNumber *num in objs) {
            AudioObjectID obj = (AudioObjectID)num.unsignedIntValue;
            pid_t pid = (pid_t)get_u32_prop(obj, kAudioProcessPropertyPID, kAudioObjectPropertyScopeGlobal, 0);
            if (pid <= 0 || is_descendant_of(pid, own)) continue;

            NSString *rawBundle = copy_cfstring_prop(obj, kAudioProcessPropertyBundleID, kAudioObjectPropertyScopeGlobal);
            if ([rawBundle isEqualToString:@"com.apple.audio.coreaudiod"]) continue;

            BOOL runningOut = get_u32_prop(obj, kAudioProcessPropertyIsRunningOutput, kAudioObjectPropertyScopeGlobal, 0) != 0;
            NSString *key = nil;
            NSString *name = nil;
            resolve_app_owner(pid, rawBundle, &key, &name, NULL);
            if (key.length == 0) continue;
            if ([key isEqualToString:@"coreaudiod"]) continue;

            cb(ud, key.UTF8String, (name.length > 0 ? name : key).UTF8String, runningOut);
        }
        return 0;
    }
}

bool vocailo_mac_exe_path(const char *exe_key, char *buf, size_t cap) {
    @autoreleasepool {
        if (!exe_key || !buf || cap == 0) return false;
        NSString *target = [[NSString stringWithUTF8String:exe_key] lowercaseString];
        if (target.length == 0) return false;

        // 1. Recherche parmi les applications lancées (bundle ID ou nom).
        for (NSRunningApplication *app in [[NSWorkspace sharedWorkspace] runningApplications]) {
            NSString *bid = app.bundleIdentifier.lowercaseString;
            if (bid.length > 0 && [bid isEqualToString:target] && app.bundleURL.path.length > 0) {
                write_cstr(buf, cap, app.bundleURL.path);
                return true;
            }
        }
        // 2. Lookup direct par bundle ID (même appli fermée : historique de sessions).
        NSURL *url = [[NSWorkspace sharedWorkspace] URLForApplicationWithBundleIdentifier:[NSString stringWithUTF8String:exe_key]];
        if (url.path.length > 0) {
            write_cstr(buf, cap, url.path);
            return true;
        }
        // 3. Parcours des processus Core Audio actifs.
        for (NSNumber *num in all_process_objects()) {
            AudioObjectID obj = (AudioObjectID)num.unsignedIntValue;
            pid_t pid = (pid_t)get_u32_prop(obj, kAudioProcessPropertyPID, kAudioObjectPropertyScopeGlobal, 0);
            if (pid <= 0) continue;
            NSString *rawBundle = copy_cfstring_prop(obj, kAudioProcessPropertyBundleID, kAudioObjectPropertyScopeGlobal);
            NSString *key = nil;
            NSString *appPath = nil;
            resolve_app_owner(pid, rawBundle, &key, NULL, &appPath);
            if ([key isEqualToString:target] && appPath.length > 0) {
                write_cstr(buf, cap, appPath);
                return true;
            }
        }
        return false;
    }
}

/// Retourne une empreinte des processus Core Audio d'une appli (0 si absente).
/// Permet à capture_loop de rouvrir le tap si l'appli redémarre ou lance un nouveau helper audio.
static NSArray<NSNumber *> *matching_process_objects(NSString *targetLower) {
    pid_t own = getpid();
    NSMutableArray<NSNumber *> *out = [NSMutableArray array];
    for (NSNumber *num in all_process_objects()) {
        AudioObjectID obj = (AudioObjectID)num.unsignedIntValue;
        pid_t pid = (pid_t)get_u32_prop(obj, kAudioProcessPropertyPID, kAudioObjectPropertyScopeGlobal, 0);
        if (pid <= 0 || is_descendant_of(pid, own)) continue;
        NSString *rawBundle = copy_cfstring_prop(obj, kAudioProcessPropertyBundleID, kAudioObjectPropertyScopeGlobal);
        NSString *key = nil;
        resolve_app_owner(pid, rawBundle, &key, NULL, NULL);
        if ([key isEqualToString:targetLower]) {
            [out addObject:num];
        }
    }
    return out;
}

uint64_t vocailo_mac_app_proc_fingerprint(const char *exe_key) {
    @autoreleasepool {
        if (!exe_key) return 0;
        NSString *target = [[NSString stringWithUTF8String:exe_key] lowercaseString];
        NSArray<NSNumber *> *objs = matching_process_objects(target);
        if (objs.count == 0) return 0;
        NSArray<NSNumber *> *sorted = [objs sortedArrayUsingSelector:@selector(compare:)];
        uint64_t h = 1469598103934665603ULL;
        for (NSNumber *n in sorted) {
            uint64_t v = n.unsignedLongLongValue;
            h ^= v;
            h *= 1099511628211ULL;
        }
        return h == 0 ? 1 : h;
    }
}

// ------------------------------------------------------------------ capture audio

typedef void (*VocailoSampleCb)(void *ud, const float *samples, size_t count);

typedef struct {
    AudioDeviceID device_id;
    AudioDeviceIOProcID io_proc;
    AudioObjectID tap_id;
    bool owns_aggregate;
    AudioStreamBasicDescription fmt;
    VocailoSampleCb cb;
    void *ud;

    // État du rééchantillonnage linéaire vers 48 kHz.
    double phase;
    float prev_sample;
    bool has_prev;
    float *mono_buf;
    size_t mono_cap;
    float *out_buf;
    size_t out_cap;
} VocailoCapture;

static void ensure_buf(float **buf, size_t *cap, size_t need) {
    if (need <= *cap) return;
    size_t ncap = (*cap == 0) ? 4096 : *cap;
    while (ncap < need) ncap *= 2;
    float *p = (float *)realloc(*buf, ncap * sizeof(float));
    if (p) {
        *buf = p;
        *cap = ncap;
    }
}

static OSStatus capture_io_proc(AudioObjectID inDevice,
                                const AudioTimeStamp *inNow,
                                const AudioBufferList *inInputData,
                                const AudioTimeStamp *inInputTime,
                                AudioBufferList *outOutputData,
                                const AudioTimeStamp *inOutputTime,
                                void *inClientData) {
    VocailoCapture *c = (VocailoCapture *)inClientData;
    if (!c || !inInputData || inInputData->mNumberBuffers == 0) return noErr;

    const AudioStreamBasicDescription *f = &c->fmt;
    BOOL isFloat = (f->mFormatFlags & kAudioFormatFlagIsFloat) != 0;
    UInt32 bits = f->mBitsPerChannel ? f->mBitsPerChannel : 32;
    UInt32 bytesPerSample = bits / 8;
    if (bytesPerSample == 0) return noErr;

    UInt32 nBuf = inInputData->mNumberBuffers;
    size_t frames = 0;

    if (nBuf > 1) {
        // Non-entrelacé : un buffer par canal.
        frames = inInputData->mBuffers[0].mDataByteSize / bytesPerSample;
        if (frames == 0) return noErr;
        ensure_buf(&c->mono_buf, &c->mono_cap, frames);
        if (!c->mono_buf) return noErr;
        float inv = 1.0f / (float)nBuf;
        for (size_t i = 0; i < frames; i++) {
            float sum = 0.0f;
            for (UInt32 b = 0; b < nBuf; b++) {
                const void *data = inInputData->mBuffers[b].mData;
                if (!data) continue;
                if (isFloat && bits == 32) {
                    sum += ((const float *)data)[i];
                } else if (!isFloat && bits == 16) {
                    sum += ((const int16_t *)data)[i] / 32768.0f;
                } else if (!isFloat && bits == 32) {
                    sum += (float)(((const int32_t *)data)[i] / 2147483648.0);
                }
            }
            c->mono_buf[i] = sum * inv;
        }
    } else {
        // Entrelacé : tous les canaux dans le buffer 0.
        const AudioBuffer *buf = &inInputData->mBuffers[0];
        if (!buf->mData || buf->mDataByteSize == 0) return noErr;
        UInt32 ch = buf->mNumberChannels ? buf->mNumberChannels : (f->mChannelsPerFrame ? f->mChannelsPerFrame : 1);
        frames = buf->mDataByteSize / (bytesPerSample * ch);
        if (frames == 0) return noErr;
        ensure_buf(&c->mono_buf, &c->mono_cap, frames);
        if (!c->mono_buf) return noErr;
        float inv = 1.0f / (float)ch;
        if (isFloat && bits == 32) {
            const float *src = (const float *)buf->mData;
            for (size_t i = 0; i < frames; i++) {
                float sum = 0.0f;
                for (UInt32 k = 0; k < ch; k++) sum += src[i * ch + k];
                c->mono_buf[i] = sum * inv;
            }
        } else if (!isFloat && bits == 16) {
            const int16_t *src = (const int16_t *)buf->mData;
            for (size_t i = 0; i < frames; i++) {
                float sum = 0.0f;
                for (UInt32 k = 0; k < ch; k++) sum += src[i * ch + k] / 32768.0f;
                c->mono_buf[i] = sum * inv;
            }
        } else if (!isFloat && bits == 32) {
            const int32_t *src = (const int32_t *)buf->mData;
            for (size_t i = 0; i < frames; i++) {
                float sum = 0.0f;
                for (UInt32 k = 0; k < ch; k++) sum += (float)(src[i * ch + k] / 2147483648.0);
                c->mono_buf[i] = sum * inv;
            }
        } else {
            return noErr;
        }
    }

    double sr = f->mSampleRate > 0.0 ? f->mSampleRate : VOCAILO_SAMPLE_RATE;
    if (fabs(sr - VOCAILO_SAMPLE_RATE) < 1.0) {
        c->cb(c->ud, c->mono_buf, frames);
        return noErr;
    }

    // Rééchantillonnage linéaire continu (ex. 44.1 kHz ou 16 kHz Bluetooth -> 48 kHz).
    double step = sr / VOCAILO_SAMPLE_RATE;
    size_t est = (size_t)ceil((double)frames / step) + 8;
    ensure_buf(&c->out_buf, &c->out_cap, est);
    if (!c->out_buf) return noErr;

    size_t out_n = 0;
    double pos = c->phase;
    while (pos < (double)frames) {
        float s0, s1;
        double frac;
        if (pos < 0.0) {
            s0 = c->has_prev ? c->prev_sample : c->mono_buf[0];
            s1 = c->mono_buf[0];
            frac = pos + 1.0;
        } else {
            size_t idx = (size_t)pos;
            frac = pos - (double)idx;
            s0 = c->mono_buf[idx];
            if (idx + 1 < frames) {
                s1 = c->mono_buf[idx + 1];
            } else {
                // On garde le dernier échantillon pour interpoler au callback suivant.
                break;
            }
        }
        c->out_buf[out_n++] = s0 + (float)frac * (s1 - s0);
        pos += step;
    }
    c->phase = pos - (double)frames;
    c->prev_sample = c->mono_buf[frames - 1];
    c->has_prev = true;

    if (out_n > 0) {
        c->cb(c->ud, c->out_buf, out_n);
    }
    return noErr;
}

static AudioDeviceID find_input_device_by_uid(NSString *uid) {
    if (uid.length == 0) {
        AudioObjectPropertyAddress addr = {
            kAudioHardwarePropertyDefaultInputDevice,
            kAudioObjectPropertyScopeGlobal,
            kAudioObjectPropertyElementMain
        };
        AudioDeviceID dev = kAudioObjectUnknown;
        UInt32 size = sizeof(dev);
        if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &addr, 0, NULL, &size, &dev) == noErr) {
            return dev;
        }
        return kAudioObjectUnknown;
    }
    AudioObjectPropertyAddress listAddr = {
        kAudioHardwarePropertyDevices,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    UInt32 size = 0;
    if (AudioObjectGetPropertyDataSize(kAudioObjectSystemObject, &listAddr, 0, NULL, &size) != noErr || size == 0) {
        return kAudioObjectUnknown;
    }
    UInt32 count = size / sizeof(AudioDeviceID);
    AudioDeviceID *devs = (AudioDeviceID *)malloc(size);
    if (!devs) return kAudioObjectUnknown;
    AudioDeviceID found = kAudioObjectUnknown;
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &listAddr, 0, NULL, &size, devs) == noErr) {
        for (UInt32 i = 0; i < count; i++) {
            NSString *duid = copy_cfstring_prop(devs[i], kAudioDevicePropertyDeviceUID, kAudioObjectPropertyScopeGlobal);
            if ([duid isEqualToString:uid]) {
                found = devs[i];
                break;
            }
        }
    }
    free(devs);
    return found;
}

static AudioObjectID create_tap_aggregate(CATapDescription *tapDesc, AudioObjectID *outTapID, char *err_buf, size_t err_cap) {
    [tapDesc setName:@"Vocailo"];
    [tapDesc setUUID:[NSUUID UUID]];
    [tapDesc setPrivate:YES];
    [tapDesc setMuteBehavior:CATapUnmuted];

    AudioObjectID tapID = kAudioObjectUnknown;
    OSStatus st = AudioHardwareCreateProcessTap(tapDesc, &tapID);
    if (st != noErr || tapID == kAudioObjectUnknown) {
        write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"AudioHardwareCreateProcessTap failed (%d)", (int)st]);
        return kAudioObjectUnknown;
    }

    NSString *tapUID = copy_cfstring_prop(tapID, kAudioTapPropertyUID, kAudioObjectPropertyScopeGlobal);
    if (tapUID.length == 0) {
        AudioHardwareDestroyProcessTap(tapID);
        write_cstr(err_buf, err_cap, @"Tap UID unavailable");
        return kAudioObjectUnknown;
    }

    NSDictionary *aggDesc = @{
        @kAudioAggregateDeviceNameKey: @"Vocailo Tap",
        @kAudioAggregateDeviceUIDKey: [[NSUUID UUID] UUIDString],
        @kAudioAggregateDeviceIsPrivateKey: @YES,
        @kAudioAggregateDeviceIsStackedKey: @NO,
        @kAudioAggregateDeviceTapAutoStartKey: @YES,
        @kAudioAggregateDeviceTapListKey: @[
            @{
                @kAudioSubTapUIDKey: tapUID,
                @kAudioSubTapDriftCompensationKey: @YES,
            }
        ],
    };

    AudioDeviceID aggID = kAudioObjectUnknown;
    st = AudioHardwareCreateAggregateDevice((__bridge CFDictionaryRef)aggDesc, &aggID);
    if (st != noErr || aggID == kAudioObjectUnknown) {
        AudioHardwareDestroyProcessTap(tapID);
        write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"AudioHardwareCreateAggregateDevice failed (%d)", (int)st]);
        return kAudioObjectUnknown;
    }

    *outTapID = tapID;
    return aggID;
}

/// kind: 0 = Mic (target = device UID ou NULL), 1 = System, 2 = App (target = exe key).
void *vocailo_mac_capture_start(int32_t kind, const char *target,
                                VocailoSampleCb cb, void *ud,
                                char *err_buf, size_t err_cap) {
    @autoreleasepool {
        AudioDeviceID dev = kAudioObjectUnknown;
        AudioObjectID tapID = kAudioObjectUnknown;
        bool ownsAgg = false;

        if (kind == 0) {
            NSString *uid = (target && target[0] != '\0') ? [NSString stringWithUTF8String:target] : nil;
            dev = find_input_device_by_uid(uid);
            if (dev == kAudioObjectUnknown) {
                write_cstr(err_buf, err_cap, @"Input device not found");
                return NULL;
            }
        } else if (kind == 1) {
            pid_t own = getpid();
            NSMutableArray<NSNumber *> *excluded = [NSMutableArray array];
            for (NSNumber *num in all_process_objects()) {
                AudioObjectID obj = (AudioObjectID)num.unsignedIntValue;
                pid_t pid = (pid_t)get_u32_prop(obj, kAudioProcessPropertyPID, kAudioObjectPropertyScopeGlobal, 0);
                if (pid > 0 && is_descendant_of(pid, own)) {
                    [excluded addObject:num];
                }
            }
            CATapDescription *desc = [[CATapDescription alloc] initStereoGlobalTapButExcludeProcesses:excluded];
            dev = create_tap_aggregate(desc, &tapID, err_buf, err_cap);
            if (dev == kAudioObjectUnknown) return NULL;
            ownsAgg = true;
        } else if (kind == 2) {
            if (!target || target[0] == '\0') {
                write_cstr(err_buf, err_cap, @"Missing target application");
                return NULL;
            }
            NSString *key = [[NSString stringWithUTF8String:target] lowercaseString];
            NSArray<NSNumber *> *objs = matching_process_objects(key);
            if (objs.count == 0) {
                write_cstr(err_buf, err_cap, @"Target application is not running");
                return NULL;
            }
            CATapDescription *desc = [[CATapDescription alloc] initStereoMixdownOfProcesses:objs];
            dev = create_tap_aggregate(desc, &tapID, err_buf, err_cap);
            if (dev == kAudioObjectUnknown) return NULL;
            ownsAgg = true;
        } else {
            write_cstr(err_buf, err_cap, @"Invalid capture kind");
            return NULL;
        }

        AudioStreamBasicDescription fmt;
        memset(&fmt, 0, sizeof(fmt));
        UInt32 fmtSize = sizeof(fmt);
        AudioObjectPropertyAddress fmtAddr = {
            kAudioDevicePropertyStreamFormat,
            kAudioDevicePropertyScopeInput,
            kAudioObjectPropertyElementMain
        };
        OSStatus st = AudioObjectGetPropertyData(dev, &fmtAddr, 0, NULL, &fmtSize, &fmt);
        if (st != noErr && tapID != kAudioObjectUnknown) {
            AudioObjectPropertyAddress tapFmtAddr = {
                kAudioTapPropertyFormat,
                kAudioObjectPropertyScopeGlobal,
                kAudioObjectPropertyElementMain
            };
            st = AudioObjectGetPropertyData(tapID, &tapFmtAddr, 0, NULL, &fmtSize, &fmt);
        }
        if (st != noErr || fmt.mSampleRate <= 0.0) {
            if (ownsAgg) AudioHardwareDestroyAggregateDevice(dev);
            if (tapID != kAudioObjectUnknown) AudioHardwareDestroyProcessTap(tapID);
            write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"Stream format unavailable (%d)", (int)st]);
            return NULL;
        }

        VocailoCapture *cap = (VocailoCapture *)calloc(1, sizeof(VocailoCapture));
        if (!cap) {
            if (ownsAgg) AudioHardwareDestroyAggregateDevice(dev);
            if (tapID != kAudioObjectUnknown) AudioHardwareDestroyProcessTap(tapID);
            write_cstr(err_buf, err_cap, @"Out of memory");
            return NULL;
        }
        cap->device_id = dev;
        cap->tap_id = tapID;
        cap->owns_aggregate = ownsAgg;
        cap->fmt = fmt;
        cap->cb = cb;
        cap->ud = ud;

        st = AudioDeviceCreateIOProcID(dev, capture_io_proc, cap, &cap->io_proc);
        if (st != noErr) {
            if (ownsAgg) AudioHardwareDestroyAggregateDevice(dev);
            if (tapID != kAudioObjectUnknown) AudioHardwareDestroyProcessTap(tapID);
            free(cap);
            write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"AudioDeviceCreateIOProcID failed (%d)", (int)st]);
            return NULL;
        }

        st = AudioDeviceStart(dev, cap->io_proc);
        if (st != noErr) {
            AudioDeviceDestroyIOProcID(dev, cap->io_proc);
            if (ownsAgg) AudioHardwareDestroyAggregateDevice(dev);
            if (tapID != kAudioObjectUnknown) AudioHardwareDestroyProcessTap(tapID);
            free(cap);
            write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"AudioDeviceStart failed (%d)", (int)st]);
            return NULL;
        }

        return cap;
    }
}

void vocailo_mac_capture_stop(void *handle) {
    VocailoCapture *cap = (VocailoCapture *)handle;
    if (!cap) return;
    if (cap->io_proc) {
        AudioDeviceStop(cap->device_id, cap->io_proc);
        AudioDeviceDestroyIOProcID(cap->device_id, cap->io_proc);
    }
    if (cap->owns_aggregate && cap->device_id != kAudioObjectUnknown) {
        AudioHardwareDestroyAggregateDevice(cap->device_id);
    }
    if (cap->tap_id != kAudioObjectUnknown) {
        AudioHardwareDestroyProcessTap(cap->tap_id);
    }
    free(cap->mono_buf);
    free(cap->out_buf);
    free(cap);
}

// ------------------------------------------------------------------ icônes d'applis

uint8_t *vocailo_mac_extract_icon_png(const char *path_cstr, size_t *out_len) {
    @autoreleasepool {
        if (!path_cstr || !out_len) return NULL;
        *out_len = 0;
        NSString *path = [NSString stringWithUTF8String:path_cstr];
        if (path.length == 0) return NULL;

        NSImage *img = [[NSWorkspace sharedWorkspace] iconForFile:path];
        if (!img) return NULL;

        const NSInteger size = 64;
        NSBitmapImageRep *rep = [[NSBitmapImageRep alloc]
            initWithBitmapDataPlanes:NULL
                          pixelsWide:size
                          pixelsHigh:size
                       bitsPerSample:8
                     samplesPerPixel:4
                            hasAlpha:YES
                            isPlanar:NO
                      colorSpaceName:NSCalibratedRGBColorSpace
                         bytesPerRow:size * 4
                        bitsPerPixel:32];
        if (!rep) return NULL;

        [NSGraphicsContext saveGraphicsState];
        NSGraphicsContext *ctx = [NSGraphicsContext graphicsContextWithBitmapImageRep:rep];
        [NSGraphicsContext setCurrentContext:ctx];
        [img drawInRect:NSMakeRect(0, 0, size, size)
               fromRect:NSZeroRect
              operation:NSCompositingOperationCopy
               fraction:1.0];
        [ctx flushGraphics];
        [NSGraphicsContext restoreGraphicsState];

        NSData *png = [rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        if (png.length == 0) return NULL;
        uint8_t *buf = (uint8_t *)malloc(png.length);
        if (!buf) return NULL;
        memcpy(buf, png.bytes, png.length);
        *out_len = png.length;
        return buf;
    }
}

// ------------------------------------------------------------------ matériel (Metal + RAM)

bool vocailo_mac_gpu_info(char *name_buf, size_t name_cap, uint64_t *out_vram_mb, bool *out_integrated) {
    @autoreleasepool {
        id<MTLDevice> dev = MTLCreateSystemDefaultDevice();
        if (!dev) return false;
        write_cstr(name_buf, name_cap, dev.name);
        uint64_t bytes = (uint64_t)dev.recommendedMaxWorkingSetSize;
        if (bytes == 0) {
            bytes = [[NSProcessInfo processInfo] physicalMemory] / 2;
        }
        uint64_t mb = bytes / (1024ULL * 1024ULL);
        if (out_vram_mb) *out_vram_mb = mb;
        // Apple Silicon dispose d'une mémoire unifiée rapide et large (>= 4 Go) : on ne la classe
        // pas comme « GPU intégré » limité (< 1 Go) pour l'affichage et la recommandation.
        if (out_integrated) *out_integrated = (mb < 1024);
        return true;
    }
}

uint64_t vocailo_mac_ram_mb(void) {
    return (uint64_t)([[NSProcessInfo processInfo] physicalMemory] / (1024ULL * 1024ULL));
}

// ------------------------------------------------------------------ dictée : focus, ancre, presse-papiers, collage, ducking

int32_t vocailo_mac_foreground_pid(void) {
    @autoreleasepool {
        NSRunningApplication *app = [[NSWorkspace sharedWorkspace] frontmostApplication];
        return app ? (int32_t)app.processIdentifier : 0;
    }
}

void vocailo_mac_restore_foreground(int32_t pid) {
    @autoreleasepool {
        if (pid <= 0) return;
        NSRunningApplication *cur = [[NSWorkspace sharedWorkspace] frontmostApplication];
        if (cur && cur.processIdentifier == pid) return;
        NSRunningApplication *app = [NSRunningApplication runningApplicationWithProcessIdentifier:(pid_t)pid];
        if (app) {
            [app activateWithOptions:0];
        }
    }
}

static double scale_factor_for_point(double lx, double ly) {
    uint32_t count = 0;
    CGDirectDisplayID displays[16];
    if (CGGetDisplaysWithPoint(CGPointMake(lx, ly), 16, displays, &count) == kCGErrorSuccess && count > 0) {
        CGRect bounds = CGDisplayBounds(displays[0]);
        size_t pw = CGDisplayPixelsWide(displays[0]);
        if (bounds.size.width > 0.0 && pw > 0) {
            return (double)pw / bounds.size.width;
        }
    }
    CGDirectDisplayID mainID = CGMainDisplayID();
    CGRect bounds = CGDisplayBounds(mainID);
    size_t pw = CGDisplayPixelsWide(mainID);
    if (bounds.size.width > 0.0 && pw > 0) {
        return (double)pw / bounds.size.width;
    }
    return 1.0;
}

bool vocailo_mac_anchor(int32_t *out_x, int32_t *out_y, bool *out_caret) {
    @autoreleasepool {
        if (!AXIsProcessTrusted()) return false;
        AXUIElementRef sys = AXUIElementCreateSystemWide();
        if (!sys) return false;

        bool found = false;
        CFTypeRef focusedElem = NULL;
        if (AXUIElementCopyAttributeValue(sys, kAXFocusedUIElementAttribute, &focusedElem) == kAXErrorSuccess && focusedElem) {
            CFTypeRef rangeVal = NULL;
            if (AXUIElementCopyAttributeValue((AXUIElementRef)focusedElem, kAXSelectedTextRangeAttribute, &rangeVal) == kAXErrorSuccess && rangeVal) {
                CFTypeRef boundsVal = NULL;
                if (AXUIElementCopyParameterizedAttributeValue((AXUIElementRef)focusedElem, kAXBoundsForRangeParameterizedAttribute, rangeVal, &boundsVal) == kAXErrorSuccess && boundsVal) {
                    CGRect rect = CGRectZero;
                    if (AXValueGetValue((AXValueRef)boundsVal, kAXValueCGRectType, &rect) && (rect.origin.x != 0 || rect.origin.y != 0)) {
                        double lx = rect.origin.x;
                        double ly = rect.origin.y + rect.size.height;
                        double sc = scale_factor_for_point(lx, ly);
                        *out_x = (int32_t)llround(lx * sc);
                        *out_y = (int32_t)llround(ly * sc);
                        *out_caret = true;
                        found = true;
                    }
                    CFRelease(boundsVal);
                }
                CFRelease(rangeVal);
            }
            CFRelease(focusedElem);
        }

        if (!found) {
            CFTypeRef appVal = NULL;
            if (AXUIElementCopyAttributeValue(sys, kAXFocusedApplicationAttribute, &appVal) == kAXErrorSuccess && appVal) {
                CFTypeRef winVal = NULL;
                if (AXUIElementCopyAttributeValue((AXUIElementRef)appVal, kAXFocusedWindowAttribute, &winVal) == kAXErrorSuccess && winVal) {
                    CFTypeRef posVal = NULL, sizeVal = NULL;
                    CGPoint pos = CGPointZero;
                    CGSize sz = CGSizeZero;
                    if (AXUIElementCopyAttributeValue((AXUIElementRef)winVal, kAXPositionAttribute, &posVal) == kAXErrorSuccess &&
                        AXUIElementCopyAttributeValue((AXUIElementRef)winVal, kAXSizeAttribute, &sizeVal) == kAXErrorSuccess &&
                        posVal && sizeVal &&
                        AXValueGetValue((AXValueRef)posVal, kAXValueCGPointType, &pos) &&
                        AXValueGetValue((AXValueRef)sizeVal, kAXValueCGSizeType, &sz)) {
                        double lx = pos.x + sz.width * 0.5;
                        double ly = pos.y + sz.height;
                        double sc = scale_factor_for_point(lx, ly);
                        *out_x = (int32_t)llround(lx * sc);
                        *out_y = (int32_t)llround(ly * sc);
                        *out_caret = false;
                        found = true;
                    }
                    if (posVal) CFRelease(posVal);
                    if (sizeVal) CFRelease(sizeVal);
                    CFRelease(winVal);
                }
                CFRelease(appVal);
            }
        }

        CFRelease(sys);
        return found;
    }
}

void *vocailo_mac_clipboard_snapshot(void) {
    @autoreleasepool {
        NSPasteboard *pb = [NSPasteboard generalPasteboard];
        NSMutableArray<NSDictionary<NSPasteboardType, NSData *> *> *items = [NSMutableArray array];
        for (NSPasteboardItem *item in pb.pasteboardItems) {
            NSMutableDictionary<NSPasteboardType, NSData *> *dict = [NSMutableDictionary dictionary];
            for (NSPasteboardType type in item.types) {
                NSData *data = [item dataForType:type];
                if (data) dict[type] = data;
            }
            if (dict.count > 0) [items addObject:dict];
        }
        if (items.count == 0) return NULL;
        return (void *)CFBridgingRetain(items);
    }
}

void vocailo_mac_clipboard_restore(void *snap) {
    @autoreleasepool {
        if (!snap) return;
        NSArray<NSDictionary<NSPasteboardType, NSData *> *> *saved = (__bridge_transfer NSArray *)snap;
        NSMutableArray<NSPasteboardItem *> *items = [NSMutableArray arrayWithCapacity:saved.count];
        for (NSDictionary<NSPasteboardType, NSData *> *dict in saved) {
            NSPasteboardItem *item = [[NSPasteboardItem alloc] init];
            for (NSPasteboardType type in dict) {
                [item setData:dict[type] forType:type];
            }
            [items addObject:item];
        }
        NSPasteboard *pb = [NSPasteboard generalPasteboard];
        [pb clearContents];
        [pb writeObjects:items];
    }
}

void vocailo_mac_clipboard_drop_snapshot(void *snap) {
    @autoreleasepool {
        if (!snap) return;
        NSArray *saved = (__bridge_transfer NSArray *)snap;
        (void)saved;
    }
}

bool vocailo_mac_clipboard_set_text(const char *utf8) {
    @autoreleasepool {
        if (!utf8) return false;
        NSString *s = [NSString stringWithUTF8String:utf8];
        if (!s) return false;
        NSPasteboard *pb = [NSPasteboard generalPasteboard];
        [pb clearContents];
        return [pb setString:s forType:NSPasteboardTypeString];
    }
}

void vocailo_mac_wait_modifiers_up(void) {
    const CGEventFlags mask = kCGEventFlagMaskCommand
                            | kCGEventFlagMaskControl
                            | kCGEventFlagMaskAlternate
                            | kCGEventFlagMaskShift;
    for (int i = 0; i < 100; i++) {
        CGEventFlags flags = CGEventSourceFlagsState(kCGEventSourceStateCombinedSessionState);
        if ((flags & mask) == 0) break;
        usleep(15000);
    }
}

bool vocailo_mac_send_cmd_v(void) {
    if (!AXIsProcessTrusted()) return false;
    CGEventSourceRef src = CGEventSourceCreate(kCGEventSourceStateHIDSystemState);
    if (!src) return false;
    const CGKeyCode kV = 9; // kVK_ANSI_V
    CGEventRef down = CGEventCreateKeyboardEvent(src, kV, true);
    CGEventRef up = CGEventCreateKeyboardEvent(src, kV, false);
    bool ok = (down != NULL && up != NULL);
    if (ok) {
        CGEventSetFlags(down, kCGEventFlagMaskCommand);
        CGEventSetFlags(up, kCGEventFlagMaskCommand);
        CGEventPost(kCGHIDEventTap, down);
        CGEventPost(kCGHIDEventTap, up);
    }
    if (down) CFRelease(down);
    if (up) CFRelease(up);
    CFRelease(src);
    return ok;
}

typedef struct {
    AudioDeviceID device_id;
    Float32 before;
    Float32 set_val;
} VocailoDuck;

void *vocailo_mac_duck_start(float factor) {
    AudioObjectPropertyAddress defAddr = {
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    AudioDeviceID dev = kAudioObjectUnknown;
    UInt32 size = sizeof(dev);
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &defAddr, 0, NULL, &size, &dev) != noErr || dev == kAudioObjectUnknown) {
        return NULL;
    }

    AudioObjectPropertyAddress volAddr = {
        kAudioHardwareServiceDeviceProperty_VirtualMainVolume,
        kAudioDevicePropertyScopeOutput,
        kAudioObjectPropertyElementMain
    };
    if (!AudioObjectHasProperty(dev, &volAddr)) return NULL;

    Boolean settable = false;
    if (AudioObjectIsPropertySettable(dev, &volAddr, &settable) != noErr || !settable) return NULL;

    Float32 before = 0.0f;
    UInt32 vSize = sizeof(before);
    if (AudioObjectGetPropertyData(dev, &volAddr, 0, NULL, &vSize, &before) != noErr) return NULL;

    Float32 set_val = before * factor;
    if (set_val < 0.0f) set_val = 0.0f;
    if (set_val > 1.0f) set_val = 1.0f;
    if (AudioObjectSetPropertyData(dev, &volAddr, 0, NULL, vSize, &set_val) != noErr) return NULL;

    VocailoDuck *d = (VocailoDuck *)malloc(sizeof(VocailoDuck));
    if (!d) return NULL;
    d->device_id = dev;
    d->before = before;
    d->set_val = set_val;
    return d;
}

void vocailo_mac_duck_stop(void *handle) {
    VocailoDuck *d = (VocailoDuck *)handle;
    if (!d) return;
    AudioObjectPropertyAddress volAddr = {
        kAudioHardwareServiceDeviceProperty_VirtualMainVolume,
        kAudioDevicePropertyScopeOutput,
        kAudioObjectPropertyElementMain
    };
    Float32 now = 0.0f;
    UInt32 vSize = sizeof(now);
    if (AudioObjectGetPropertyData(d->device_id, &volAddr, 0, NULL, &vSize, &now) == noErr) {
        if (fabsf(now - d->set_val) < 0.02f) {
            AudioObjectSetPropertyData(d->device_id, &volAddr, 0, NULL, vSize, &d->before);
        }
    }
    free(d);
}
