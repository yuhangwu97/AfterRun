// Foundation grants access to the item it moved without needing to list the
// user's Trash. No Finder automation, shell commands, or fallback deletion.
#import <Foundation/Foundation.h>
#include <libproc.h>
#include <stdio.h>
#include <unistd.h>

// The caller holds a nonblocking exclusive descriptor on this exact inode.
// Require a positive observation of this process, not just an empty result.
// Kernel visibility is limited to processes this app may inspect.
int ar_sole_holder(const char *path) {
    int pids[2] = {0, 0};
    int n = proc_listpidspath(PROC_ALL_PIDS, 0, path, 0, pids, sizeof(pids));
    return n == sizeof(int) && pids[0] == getpid();
}

// Both options are mandatory: never overwrite an occupied recovery path, nor
// traverse even an intermediate symlink. Fail closed on unsupported volumes.
int ar_rename_exclusive(const char *src, const char *dst) {
    return renamex_np(src, dst, RENAME_EXCL | RENAME_NOFOLLOW_ANY);
}

// Only the application-private staging path is passed to this API. Directory
// lookup provides the deterministic fallback location for crash recovery.
int ar_trash_url(const char *path, int directory, char *out, size_t capacity) {
    @autoreleasepool {
        NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path
                                                  isDirectory:directory != 0
                                                relativeToURL:nil];
        NSFileManager *fm = NSFileManager.defaultManager;
        NSError *error = nil;
        NSURL *result = nil;
        if (directory) {
            result = [fm URLForDirectory:NSTrashDirectory
                                inDomain:NSUserDomainMask
                       appropriateForURL:url
                                  create:NO
                                   error:&error];
        } else if (![fm trashItemAtURL:url resultingItemURL:&result error:&error]) {
            return error.code ? (int)error.code : -1;
        }
        if (![result getFileSystemRepresentation:out maxLength:capacity]) {
            return error.code ? (int)error.code : -1;
        }
        return 0;
    }
}
