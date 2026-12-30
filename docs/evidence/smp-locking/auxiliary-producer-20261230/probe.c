#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/reboot.h>
#include <stdio.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/reboot.h>
#include <sys/stat.h>
#include <unistd.h>

static void show_file(const char *path) {
    char buf[4096];
    int fd = open(path, O_RDONLY);
    if (fd < 0) {
        printf("AUXFILE %s ERROR %d\n", path, errno);
        return;
    }
    printf("AUXFILE %s\n", path);
    for (;;) {
        ssize_t n = read(fd, buf, sizeof(buf));
        if (n <= 0)
            break;
        fwrite(buf, 1, (size_t)n, stdout);
        if (n > 0 && buf[n - 1] != '\n')
            fputc('\n', stdout);
    }
    close(fd);
}

static void dump_bus(const char *path) {
    DIR *dir = opendir(path);
    struct dirent *ent;
    if (!dir) {
        printf("AUXDIR %s ERROR %d\n", path, errno);
        return;
    }
    printf("AUXDIR %s\n", path);
    while ((ent = readdir(dir)) != NULL) {
        char child[512];
        if (!strcmp(ent->d_name, ".") || !strcmp(ent->d_name, ".."))
            continue;
        printf("AUXENT %s/%s\n", path, ent->d_name);
        snprintf(child, sizeof(child), "%s/%s/uevent", path, ent->d_name);
        show_file(child);
        snprintf(child, sizeof(child), "%s/%s/modalias", path, ent->d_name);
        show_file(child);
    }
    closedir(dir);
}

int main(void) {
    setbuf(stdout, NULL);
    mkdir("/sys", 0755);
    if (mount("sysfs", "/sys", "sysfs", 0, NULL) != 0) {
        printf("AUXPROBE: mount failed %d\n", errno);
        return 1;
    }
    puts("AUXPROBE:start");
    dump_bus("/sys/bus/auxiliary/devices");
    dump_bus("/sys/bus/acpi/devices");
    puts("AUXPROBE:done");
    sync();
    reboot(LINUX_REBOOT_CMD_POWER_OFF);
    return 0;
}
