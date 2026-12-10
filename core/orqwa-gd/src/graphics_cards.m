// Which graphics cards this Mac has, asked before Godot starts its renderer (R369).
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#include <stddef.h>

// Writes their names, one a line, as a C string of at most `size` bytes to `names`.
void orqwa_graphics_cards(char *names, size_t size) {
    if (size == 0) {
        return;
    }
    names[0] = '\0';
    @autoreleasepool {
        NSMutableArray<NSString *> *found = [NSMutableArray array];
        for (id<MTLDevice> device in MTLCopyAllDevices()) {
            [found addObject:device.name];
        }
        // Left empty if it does not fit: no card is known then.
        if (![[found componentsJoinedByString:@"\n"] getCString:names
                                                      maxLength:size
                                                       encoding:NSUTF8StringEncoding]) {
            names[0] = '\0';
        }
    }
}
