#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MAX_INIT_ARGS 32
#define MAX_INIT_ENVS 32
static const char *argv_init[MAX_INIT_ARGS + 2] = { "init", NULL };
static const char *envp_init[MAX_INIT_ENVS + 2] = { "HOME=/", "TERM=linux", NULL };
static const char *panic_later, *panic_param;

static char *skip_spaces(char *s) { while (isspace((unsigned char)*s)) s++; return s; }

/* Verbatim pinned next_arg, with the same destructive mutations. */
static char *next_arg(char *args, char **param, char **val) {
    unsigned int i, equals = 0;
    int in_quote = 0, quoted = 0;
    if (*args == '"') { args++; in_quote = 1; quoted = 1; }
    for (i = 0; args[i]; i++) {
        if (isspace((unsigned char)args[i]) && !in_quote) break;
        if (equals == 0 && args[i] == '=') equals = i;
        if (args[i] == '"') in_quote = !in_quote;
    }
    *param = args;
    if (!equals) *val = NULL;
    else {
        args[equals] = '\0';
        *val = args + equals + 1;
        if (**val == '"') {
            (*val)++;
            if (args[i - 1] == '"') args[i - 1] = '\0';
        }
    }
    if (quoted && i > 0 && args[i - 1] == '"') args[i - 1] = '\0';
    if (args[i]) { args[i] = '\0'; args += i + 1; } else args += i;
    return skip_spaces(args);
}

static void repair_env_string(char *param, char *val) {
    if (val) {
        if (val == param + strlen(param) + 1) val[-1] = '=';
        else if (val == param + strlen(param) + 2) {
            val[-2] = '=';
            memmove(val - 1, val, strlen(val) + 1);
        } else abort();
    }
}

/* Array portion of pinned unknown_bootoption, with filters removed. */
static int unknown(char *param, char *val) {
    size_t len = strlen(param);
    repair_env_string(param, val);
    if (panic_later) return 0;
    if (val) {
        unsigned int i;
        for (i = 0; envp_init[i]; i++) {
            if (!strncmp(param, envp_init[i], len + 1)) break;
            if (i == MAX_INIT_ENVS) { panic_later = "env"; panic_param = param; }
        }
        envp_init[i] = param;
    } else {
        unsigned int i;
        for (i = 0; argv_init[i]; i++) {
            if (i == MAX_INIT_ARGS) { panic_later = "init"; panic_param = param; }
        }
        argv_init[i] = param;
    }
    return 0;
}

static int set_init_arg(char *param, char *val) {
    unsigned int i;
    if (panic_later) return 0;
    repair_env_string(param, val);
    for (i = 0; argv_init[i]; i++) {
        if (i == MAX_INIT_ARGS) { panic_later = "init"; panic_param = param; return 0; }
    }
    argv_init[i] = param;
    return 0;
}

static void dump(const char *tag) {
    unsigned int i;
    printf("%s panic=%s param=%s\n", tag, panic_later ? panic_later : "-", panic_param ? panic_param : "-");
    for (i = 0; i < MAX_INIT_ARGS + 2; i++) printf("a%u=%s\n", i, argv_init[i] ? argv_init[i] : "NULL");
    for (i = 0; i < MAX_INIT_ENVS + 2; i++) printf("e%u=%s\n", i, envp_init[i] ? envp_init[i] : "NULL");
}

int main(int argc, char **argv) {
    char *buf, *args, *param, *val, *after = NULL;
    if (argc != 2) return 2;
    buf = strdup(argv[1]);
    args = buf;
    while (*args) {
        args = next_arg(args, &param, &val);
        if (!val && !strcmp(param, "--")) { after = args; break; }
        unknown(param, val);
        dump("token");
    }
    if (after) {
        args = after;
        while (*args) {
            args = next_arg(args, &param, &val);
            set_init_arg(param, val);
            dump("init-token");
        }
    }
    dump("final");
    free(buf);
    return 0;
}
