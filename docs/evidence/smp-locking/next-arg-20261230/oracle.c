#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static char *skip_spaces(char *str)
{
    while (isspace((unsigned char)*str))
        str++;
    return str;
}

/* Verbatim algorithm from the pinned lib/cmdline.c next_arg. */
char *next_arg(char *args, char **param, char **val)
{
    unsigned int i, equals = 0;
    int in_quote = 0, quoted = 0;

    if (*args == '"') {
        args++;
        in_quote = 1;
        quoted = 1;
    }

    for (i = 0; args[i]; i++) {
        if (isspace((unsigned char)args[i]) && !in_quote)
            break;
        if (equals == 0) {
            if (args[i] == '=')
                equals = i;
        }
        if (args[i] == '"')
            in_quote = !in_quote;
    }

    *param = args;
    if (!equals)
        *val = NULL;
    else {
        args[equals] = '\0';
        *val = args + equals + 1;
        if (**val == '"') {
            (*val)++;
            if (args[i-1] == '"')
                args[i-1] = '\0';
        }
    }
    if (quoted && i > 0 && args[i-1] == '"')
        args[i-1] = '\0';

    if (args[i]) {
        args[i] = '\0';
        args += i + 1;
    } else
        args += i;
    return skip_spaces(args);
}

int main(int argc, char **argv)
{
    int i;
    for (i = 1; i < argc; i++) {
        char *args = strdup(argv[i]);
        char *original = args;
        if (!args)
            return 2;
        args = skip_spaces(args);
        while (*args) {
            char *param, *val;
            args = next_arg(args, &param, &val);
            if (!val && strcmp(param, "--") == 0)
                break;
            printf("%s|%s\n", param, val ? val : "<NULL>");
        }
        free(original);
    }
    return 0;
}
